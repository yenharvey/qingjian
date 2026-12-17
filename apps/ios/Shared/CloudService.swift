import Foundation
import Network

/// 云端大模型的网络收发：系统 `URLSession` 发请求、`NWPathMonitor` 看网络。
///
/// 请求体、提示词与回复解析都在 Rust（`qingjian-predict` 的不联网部分），这里只把 Rust 给的请求体原样发出去、
/// 把响应原文交回 Rust，外加防抖、取消与账户失败后的暂停。TLS、代理由系统处理，键盘扩展不链网络库。
final class CloudService {
    static let shared = CloudService()

    struct Config {
        let baseURL: String
        let model: String
        let apiKey: String

        var isConfigured: Bool {
            !baseURL.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                && !model.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                && !apiKey.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        }

        func chatCompletionsURL() -> URL? {
            var trimmed = baseURL.trimmingCharacters(in: .whitespacesAndNewlines)
            while trimmed.hasSuffix("/") {
                trimmed.removeLast()
            }
            guard !trimmed.isEmpty else { return nil }
            if trimmed.hasSuffix("/chat/completions") {
                return URL(string: trimmed)
            }
            if trimmed.hasSuffix("/v1") {
                return URL(string: "\(trimmed)/chat/completions")
            }
            return URL(string: "\(trimmed)/v1/chat/completions")
        }
    }

    private let session: URLSession
    private let pathMonitor = NWPathMonitor()
    private let monitorQueue = DispatchQueue(label: "app.qingjian.cloud.network", qos: .utility)
    private let lock = NSLock()
    private var _isOnWifi: Bool = true
    private var _isConnected: Bool = true
    private var activePredictTask: URLSessionDataTask?
    private var activeTranslateTask: URLSessionDataTask?
    private var activeGlossTask: URLSessionDataTask?
    private let decoder = JSONDecoder()
    private var predictDebounceWork: DispatchWorkItem?
    private var lastPredictStart: TimeInterval = 0
    private var lastPredictSeq: UInt64 = 0
    private var accountSuspendedUntil: TimeInterval = 0

    private init() {
        let cfg = URLSessionConfiguration.ephemeral
        cfg.timeoutIntervalForRequest = 10
        cfg.timeoutIntervalForResource = 12
        cfg.waitsForConnectivity = false
        cfg.httpMaximumConnectionsPerHost = 2
        self.session = URLSession(configuration: cfg)

        pathMonitor.pathUpdateHandler = { [weak self] path in
            guard let self else { return }
            self.lock.lock()
            self._isConnected = (path.status == .satisfied)
            self._isOnWifi = path.usesInterfaceType(.wifi) || path.usesInterfaceType(.wiredEthernet)
            self.lock.unlock()
        }
        pathMonitor.start(queue: monitorQueue)
    }

    var isOnWifi: Bool {
        lock.lock()
        defer { lock.unlock() }
        return _isOnWifi
    }

    var isConnected: Bool {
        lock.lock()
        defer { lock.unlock() }
        return _isConnected
    }

    static func currentConfig() -> Config {
        Config(
            baseURL: SharedStore.cloudBaseUrl,
            model: SharedStore.cloudModel,
            apiKey: SecretStore.cloudApiKey
        )
    }

    func canRunAutomaticPredict() -> Bool {
        guard SharedStore.cloudPredict else { return false }
        guard Self.currentConfig().isConfigured else { return false }
        if SharedStore.cloudWifiOnly && !isOnWifi {
            return false
        }
        return Date().timeIntervalSince1970 >= accountSuspendedUntil
    }

    func canRunGlossFill() -> Bool {
        guard SharedStore.glossFill else { return false }
        guard Self.currentConfig().isConfigured else { return false }
        if SharedStore.cloudWifiOnly && !isOnWifi {
            return false
        }
        return Date().timeIntervalSince1970 >= accountSuspendedUntil
    }

    func cancelPredict() {
        predictDebounceWork?.cancel()
        predictDebounceWork = nil
        activePredictTask?.cancel()
        activePredictTask = nil
    }

    func cancelTranslate() {
        activeTranslateTask?.cancel()
        activeTranslateTask = nil
    }

    func cancelAll() {
        cancelPredict()
        cancelTranslate()
        activeGlossTask?.cancel()
        activeGlossTask = nil
    }

    // MARK: - 测试连接（宿主 App 设置页）

    func testConnection(config: Config, completion: @escaping (Result<String, Error>) -> Void) {
        guard config.isConfigured else {
            completion(.failure(CloudError.message("请先填写接口地址、模型名与密钥")))
            return
        }
        guard let url = config.chatCompletionsURL() else {
            completion(.failure(CloudError.message("接口地址格式不正确")))
            return
        }
        guard let body = Self.takeRustString(qj_mobile_connection_test_body(config.model)) else {
            completion(.failure(CloudError.message("请求体构造失败")))
            return
        }
        let start = CFAbsoluteTimeGetCurrent()
        performChatRequest(url: url, apiKey: config.apiKey, body: body, timeout: 10) { result in
            let elapsedMs = Int((CFAbsoluteTimeGetCurrent() - start) * 1000)
            DispatchQueue.main.async {
                switch result {
                case .success(let response):
                    if Self.takeRustString(qj_mobile_reply_content(response)) == nil {
                        completion(.failure(CloudError.message("连上了，但模型未返回内容，请换个模型试试")))
                    } else {
                        completion(.success("连上了：\(config.model)，用时 \(elapsedMs) 毫秒"))
                    }
                case .failure(let error):
                    completion(.failure(error))
                }
            }
        }
    }

    // MARK: - 云联想（组句 + 问字模式）

    /// `qj_mobile_take_prediction_request_json` 交出的一条请求。
    private struct PredictionOutbound: Decodable {
        let seq: UInt64?
        let manual: Bool?
        let body: String?
        let cancelled: Bool?
    }

    /// 防抖后发出 Rust 给的请求体；响应原文连同序号交给 `onResponse`，由 Rust 解析。
    func submitPredictionRequestJSON(
        _ requestJSON: String,
        onResponse: @escaping (_ seq: UInt64, _ response: String) -> Void
    ) {
        guard let outbound = try? decoder.decode(PredictionOutbound.self, from: Data(requestJSON.utf8)) else {
            return
        }
        if outbound.cancelled == true {
            cancelPredict()
            return
        }
        guard let seq = outbound.seq, seq > 0, let body = outbound.body else { return }
        let manual = outbound.manual ?? false

        let config = Self.currentConfig()
        guard config.isConfigured, let url = config.chatCompletionsURL() else { return }
        if !manual && SharedStore.cloudWifiOnly && !isOnWifi { return }
        if Date().timeIntervalSince1970 < accountSuspendedUntil { return }

        lastPredictSeq = seq
        predictDebounceWork?.cancel()

        let work = DispatchWorkItem { [weak self] in
            guard let self, self.lastPredictSeq == seq else { return }
            self.executePredict(url: url, config: config, seq: seq, body: body, onResponse: onResponse)
        }
        predictDebounceWork = work

        let now = CFAbsoluteTimeGetCurrent()
        let debounceSec: TimeInterval = manual ? 0.05 : 0.50
        let minGap = max(0, (lastPredictStart + 1.0) - now)
        let delay = max(debounceSec, minGap)
        DispatchQueue.main.asyncAfter(deadline: .now() + delay, execute: work)
    }

    private func executePredict(
        url: URL,
        config: Config,
        seq: UInt64,
        body: String,
        onResponse: @escaping (_ seq: UInt64, _ response: String) -> Void
    ) {
        activePredictTask?.cancel()
        lastPredictStart = CFAbsoluteTimeGetCurrent()

        activePredictTask = performChatRequest(url: url, apiKey: config.apiKey, body: body, timeout: 6) { [weak self] result in
            guard let self else { return }
            switch result {
            case .success(let response):
                DispatchQueue.main.async {
                    guard self.lastPredictSeq == seq else { return }
                    onResponse(seq, response)
                }
            case .failure(let error):
                self.noteFailure(error)
                DiagnosticsLog.warn("cloud predict failed err=\(error.localizedDescription)")
            }
        }
    }

    // MARK: - 云端释义兜底（攒批写入个人释义表）

    /// `qj_mobile_take_gloss_request_json` 交出的一批请求。
    private struct GlossOutbound: Decodable {
        let id: UInt64
        let body: String
    }

    /// 能发下一批释义：开关与配置都在、上一批已经回来。没到时间别从 Rust 取，免得取走的词发不出去。
    var canSendGloss: Bool {
        activeGlossTask == nil && canRunGlossFill()
    }

    /// 发出 Rust 给的一批释义请求；响应原文连同编号交给 `onResponse`，由 Rust 解析。
    func submitGlossRequestJSON(
        _ requestJSON: String,
        onResponse: @escaping (_ id: UInt64, _ response: String) -> Void
    ) {
        guard canSendGloss else { return }
        let config = Self.currentConfig()
        guard let url = config.chatCompletionsURL(),
              let outbound = try? decoder.decode(GlossOutbound.self, from: Data(requestJSON.utf8))
        else { return }

        activeGlossTask = performChatRequest(url: url, apiKey: config.apiKey, body: outbound.body, timeout: 10) { [weak self] result in
            defer {
                DispatchQueue.main.async { self?.activeGlossTask = nil }
            }
            switch result {
            case .success(let response):
                DispatchQueue.main.async {
                    onResponse(outbound.id, response)
                }
            case .failure(let error):
                self?.noteFailure(error)
                DiagnosticsLog.warn("cloud gloss failed err=\(error.localizedDescription)")
            }
        }
    }

    // MARK: - 快捷翻译（键盘内联翻译条）

    func translate(
        text: String,
        sourceLanguage: String,
        targetLanguage: String,
        completion: @escaping (Result<String, Error>) -> Void
    ) {
        let config = Self.currentConfig()
        guard config.isConfigured, let url = config.chatCompletionsURL() else {
            completion(.failure(CloudError.message("请先在青简「设置 → 云端大模型」填写密钥")))
            return
        }
        guard let body = Self.takeRustString(
            qj_mobile_translate_body(config.model, text, sourceLanguage, targetLanguage)
        ) else {
            completion(.success(""))
            return
        }
        activeTranslateTask?.cancel()

        activeTranslateTask = performChatRequest(url: url, apiKey: config.apiKey, body: body, timeout: 10) { result in
            DispatchQueue.main.async {
                switch result {
                case .success(let response):
                    if let translated = Self.takeRustString(
                        qj_mobile_translate_reply(response, sourceLanguage, targetLanguage)
                    ) {
                        completion(.success(translated))
                    } else {
                        completion(.failure(CloudError.message("模型返回格式异常")))
                    }
                case .failure(let error):
                    if (error as NSError).code == NSURLErrorCancelled {
                        return
                    }
                    completion(.failure(error))
                }
            }
        }
    }

    // MARK: - HTTP 底层

    /// 密钥无效、余额不足这类账户失败之后五分钟内不再自动请求。
    private func noteFailure(_ error: Error) {
        if case CloudError.accountFailure = error {
            accountSuspendedUntil = Date().timeIntervalSince1970 + 300
        }
    }

    /// 把 Rust 给的请求体原样发出去，2xx 时回响应原文。
    @discardableResult
    private func performChatRequest(
        url: URL,
        apiKey: String,
        body: String,
        timeout: TimeInterval,
        completion: @escaping (Result<String, Error>) -> Void
    ) -> URLSessionDataTask? {
        var request = URLRequest(url: url)
        request.httpMethod = "POST"
        request.timeoutInterval = timeout
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.setValue("Bearer \(apiKey.trimmingCharacters(in: .whitespacesAndNewlines))", forHTTPHeaderField: "Authorization")
        request.httpBody = Data(body.utf8)

        let task = session.dataTask(with: request) { data, response, error in
            if let error {
                let nsErr = error as NSError
                if nsErr.code == NSURLErrorCancelled {
                    completion(.failure(error))
                    return
                }
                if nsErr.code == NSURLErrorTimedOut {
                    completion(.failure(CloudError.message("请求超时，请检查接口地址和网络")))
                    return
                }
                completion(.failure(CloudError.message("连不上：\(error.localizedDescription)")))
                return
            }
            guard let http = response as? HTTPURLResponse else {
                completion(.failure(CloudError.message("无有效 HTTP 响应")))
                return
            }
            if http.statusCode == 401 || http.statusCode == 402 || http.statusCode == 403 {
                completion(.failure(CloudError.accountFailure("密钥无效、余额不足或没有权限 (HTTP \(http.statusCode))")))
                return
            }
            guard (200...299).contains(http.statusCode), let data else {
                completion(.failure(CloudError.message("服务返回 HTTP \(http.statusCode)")))
                return
            }
            completion(.success(String(decoding: data, as: UTF8.self)))
        }
        task.resume()
        return task
    }

    /// 接过 Rust 分配的字符串并释放；空指针得 `nil`。
    private static func takeRustString(_ ptr: UnsafeMutablePointer<CChar>?) -> String? {
        guard let ptr else { return nil }
        defer { qj_mobile_string_free(ptr) }
        return String(cString: ptr)
    }

    enum CloudError: LocalizedError {
        case message(String)
        case accountFailure(String)

        var errorDescription: String? {
            switch self {
            case .message(let msg), .accountFailure(let msg):
                return msg
            }
        }
    }
}
