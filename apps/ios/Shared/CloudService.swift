import Foundation
import Network

/// 基于 Apple 原生 `URLSession` 与 `NWPathMonitor` 的云端大模型服务。
///
/// 职责：
/// - 在键盘扩展 `.appex` 内零 Rust 网络依赖承载 **云联想**、**云端释义兜底** 与 **内联快捷翻译**；
/// - 在宿主 App 设置页提供 **测试连接**；
/// - TLS/HTTP3/系统代理/缓冲全部由系统 `nsurlsessiond` 进程外处理，守住 `.appex` 48 MB 内存红线。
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
        let start = CFAbsoluteTimeGetCurrent()
        let body: [String: Any] = [
            "model": config.model.trimmingCharacters(in: .whitespacesAndNewlines),
            "messages": [
                ["role": "system", "content": "Reply with JSON: {\"ok\":true}"],
                ["role": "user", "content": "ping"],
            ],
            "max_tokens": 16,
            "temperature": 0,
        ]
        performChatRequest(url: url, apiKey: config.apiKey, body: body, timeout: 10) { result in
            let elapsedMs = Int((CFAbsoluteTimeGetCurrent() - start) * 1000)
            DispatchQueue.main.async {
                switch result {
                case .success(let content):
                    if content.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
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

    func submitPredictionRequestJSON(
        _ requestJSON: String,
        onResult: @escaping (_ resultJSON: String) -> Void
    ) {
        guard let data = requestJSON.data(using: .utf8),
              let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any]
        else { return }

        if (obj["cancelled"] as? Bool) == true {
            cancelPredict()
            return
        }

        let seq = (obj["seq"] as? NSNumber)?.uint64Value ?? 0
        let manual = (obj["manual"] as? Bool) ?? false
        let kind = (obj["kind"] as? String) ?? "compose"
        guard seq > 0 else { return }

        let config = Self.currentConfig()
        guard config.isConfigured, let url = config.chatCompletionsURL() else { return }
        if !manual && SharedStore.cloudWifiOnly && !isOnWifi { return }
        if Date().timeIntervalSince1970 < accountSuspendedUntil { return }

        lastPredictSeq = seq
        predictDebounceWork?.cancel()

        let work = DispatchWorkItem { [weak self] in
            guard let self, self.lastPredictSeq == seq else { return }
            self.executePredict(url: url, config: config, seq: seq, kind: kind, payload: obj, onResult: onResult)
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
        kind: String,
        payload: [String: Any],
        onResult: @escaping (_ resultJSON: String) -> Void
    ) {
        activePredictTask?.cancel()
        lastPredictStart = CFAbsoluteTimeGetCurrent()

        let systemPrompt = (kind == "question") ? Self.questionSystemPrompt : Self.composeSystemPrompt
        let userDict: [String: Any]
        if kind == "question" {
            userDict = [
                "letters": payload["letters"] as? String ?? "",
                "pinyin": payload["pinyin"] as? String ?? "",
                "question": payload["local_sentence"] as? String ?? "",
                "max_items": payload["max_items"] as? Int ?? 4,
            ]
        } else {
            userDict = [
                "letters": payload["letters"] as? String ?? "",
                "pinyin": payload["pinyin"] as? String ?? "",
                "syllables": payload["syllables"] as? Int ?? 0,
                "before": payload["before"] as? String ?? "",
                "after": payload["after"] as? String ?? "",
                "local_sentence": payload["local_sentence"] as? String ?? "",
                "local_candidates": payload["local_candidates"] as? [String] ?? [],
                "max_items": payload["max_items"] as? Int ?? 4,
                "want_sentence": payload["want_sentence"] as? Bool ?? true,
            ]
        }
        guard let userData = try? JSONSerialization.data(withJSONObject: userDict),
              let userContent = String(data: userData, encoding: .utf8)
        else { return }

        let body: [String: Any] = [
            "model": config.model.trimmingCharacters(in: .whitespacesAndNewlines),
            "messages": [
                ["role": "system", "content": systemPrompt],
                ["role": "user", "content": userContent],
            ],
            "temperature": 0.2,
            "max_tokens": 180,
            "response_format": ["type": "json_object"],
        ]

        activePredictTask = performChatRequest(url: url, apiKey: config.apiKey, body: body, timeout: 6) { [weak self] result in
            guard let self else { return }
            switch result {
            case .success(let raw):
                guard let parsed = Self.parsePredictionReply(raw: raw, seq: seq, isQuestion: kind == "question") else {
                    return
                }
                DispatchQueue.main.async {
                    guard self.lastPredictSeq == seq else { return }
                    onResult(parsed)
                }
            case .failure(let error):
                if case CloudError.accountFailure = error {
                    self.accountSuspendedUntil = Date().timeIntervalSince1970 + 300
                }
                DiagnosticsLog.warn("cloud predict failed err=\(error.localizedDescription)")
            }
        }
    }

    // MARK: - 云端释义兜底（攒批写入个人释义表）

    func submitGlossBatchJSON(
        _ batchJSON: String,
        onResult: @escaping (_ resultJSON: String) -> Void
    ) {
        guard activeGlossTask == nil else { return }
        guard canRunGlossFill() else { return }
        let config = Self.currentConfig()
        guard let url = config.chatCompletionsURL() else { return }
        guard let data = batchJSON.data(using: .utf8),
              let items = try? JSONSerialization.jsonObject(with: data) as? [[String: Any]],
              !items.isEmpty
        else { return }

        var byLang: [String: [String]] = [:]
        for item in items {
            guard let lang = item["language"] as? String,
                  let word = item["word"] as? String,
                  !word.isEmpty
            else { continue }
            byLang[lang, default: []].append(word)
        }
        guard let (lang, words) = byLang.first, !words.isEmpty else { return }

        let systemPrompt = Self.glossSystemPrompt(language: lang)
        guard let userData = try? JSONSerialization.data(withJSONObject: ["words": words]),
              let userContent = String(data: userData, encoding: .utf8)
        else { return }

        let body: [String: Any] = [
            "model": config.model.trimmingCharacters(in: .whitespacesAndNewlines),
            "messages": [
                ["role": "system", "content": systemPrompt],
                ["role": "user", "content": userContent],
            ],
            "temperature": 0.1,
            "max_tokens": 256,
            "response_format": ["type": "json_object"],
        ]

        activeGlossTask = performChatRequest(url: url, apiKey: config.apiKey, body: body, timeout: 10) { [weak self] result in
            defer {
                DispatchQueue.main.async { self?.activeGlossTask = nil }
            }
            switch result {
            case .success(let raw):
                guard let outJSON = Self.parseGlossReply(raw: raw, language: lang) else { return }
                DispatchQueue.main.async {
                    onResult(outJSON)
                }
            case .failure(let error):
                if case CloudError.accountFailure = error {
                    self?.accountSuspendedUntil = Date().timeIntervalSince1970 + 300
                }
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
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else {
            completion(.success(""))
            return
        }
        let config = Self.currentConfig()
        guard config.isConfigured, let url = config.chatCompletionsURL() else {
            completion(.failure(CloudError.message("请先在青简「设置 → 云端大模型」填写密钥")))
            return
        }
        activeTranslateTask?.cancel()

        var userDict: [String: Any] = [
            "text": trimmed,
            "target_language": targetLanguage,
        ]
        if !sourceLanguage.isEmpty && sourceLanguage != targetLanguage {
            userDict["source_language"] = sourceLanguage
        }
        guard let userData = try? JSONSerialization.data(withJSONObject: userDict),
              let userContent = String(data: userData, encoding: .utf8)
        else { return }

        let body: [String: Any] = [
            "model": config.model.trimmingCharacters(in: .whitespacesAndNewlines),
            "messages": [
                ["role": "system", "content": Self.translateSystemPrompt],
                ["role": "user", "content": userContent],
            ],
            "temperature": 0.2,
            "max_tokens": 512,
            "response_format": ["type": "json_object"],
        ]

        activeTranslateTask = performChatRequest(url: url, apiKey: config.apiKey, body: body, timeout: 10) { result in
            DispatchQueue.main.async {
                switch result {
                case .success(let raw):
                    if let translated = Self.parseTranslateReply(raw: raw) {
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

    @discardableResult
    private func performChatRequest(
        url: URL,
        apiKey: String,
        body: [String: Any],
        timeout: TimeInterval,
        completion: @escaping (Result<String, Error>) -> Void
    ) -> URLSessionDataTask? {
        guard let bodyData = try? JSONSerialization.data(withJSONObject: body) else {
            completion(.failure(CloudError.message("请求体构造失败")))
            return nil
        }
        var request = URLRequest(url: url)
        request.httpMethod = "POST"
        request.timeoutInterval = timeout
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.setValue("Bearer \(apiKey.trimmingCharacters(in: .whitespacesAndNewlines))", forHTTPHeaderField: "Authorization")
        request.httpBody = bodyData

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
            guard let json = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
                  let choices = json["choices"] as? [[String: Any]],
                  let first = choices.first,
                  let message = first["message"] as? [String: Any],
                  let content = message["content"] as? String
            else {
                completion(.failure(CloudError.message("响应解析失败")))
                return
            }
            completion(.success(content))
        }
        task.resume()
        return task
    }

    // MARK: - JSON 清洗与解析（对齐 crates/qingjian-predict）

    private static func extractJSONObject(from raw: String) -> [String: Any]? {
        var text = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        if text.hasPrefix("```") {
            if let firstNewline = text.firstIndex(of: "\n") {
                text = String(text[text.index(after: firstNewline)...])
            }
            if text.hasSuffix("```") {
                text = String(text.dropLast(3))
            }
            text = text.trimmingCharacters(in: .whitespacesAndNewlines)
        }
        if let data = text.data(using: .utf8),
           let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any] {
            return obj
        }
        if let start = text.firstIndex(of: "{"),
           let end = text.lastIndex(of: "}"),
           start < end {
            let slice = String(text[start...end])
            if let data = slice.data(using: .utf8),
               let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any] {
                return obj
            }
        }
        return nil
    }

    private static func parsePredictionReply(raw: String, seq: UInt64, isQuestion: Bool) -> String? {
        guard let obj = extractJSONObject(from: raw) else { return nil }
        var outWords: [[String: Any]] = []
        let sourceList = (isQuestion ? obj["answers"] : obj["words"]) as? [[String: Any]] ?? []
        for item in sourceList {
            guard let text = (item["text"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines),
                  !text.isEmpty
            else { continue }
            let pinyin = (item["pinyin"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
            if isQuestion {
                outWords.append([
                    "text": text,
                    "pinyin": "",
                    "reading": pinyin,
                ])
            } else {
                outWords.append([
                    "text": text,
                    "pinyin": pinyin,
                ])
            }
        }
        var payload: [String: Any] = [
            "seq": seq,
            "words": outWords,
        ]
        if !isQuestion, let sentence = (obj["sentence"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines),
           !sentence.isEmpty {
            payload["sentence"] = sentence
        }
        guard let outData = try? JSONSerialization.data(withJSONObject: payload) else { return nil }
        return String(data: outData, encoding: .utf8)
    }

    private static func parseGlossReply(raw: String, language: String) -> String? {
        guard let obj = extractJSONObject(from: raw),
              let items = obj["items"] as? [[String: Any]]
        else { return nil }
        var results: [[String: Any]] = []
        for item in items {
            guard let word = (item["w"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines),
                  !word.isEmpty,
                  let rawSenses = item["senses"] as? [[String: Any]]
            else { continue }
            let pos = (item["pos"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines)
            var senses: [[String: Any]] = []
            for rawSense in rawSenses.prefix(2) {
                guard let t = (rawSense["t"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines),
                      !t.isEmpty
                else { continue }
                var s: [String: Any] = ["text": t]
                if let pos, !pos.isEmpty {
                    s["pos"] = pos
                }
                if let r = (rawSense["r"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines),
                   !r.isEmpty {
                    s["reading"] = r
                }
                senses.append(s)
            }
            if !senses.isEmpty {
                results.append([
                    "language": language,
                    "word": word,
                    "senses": senses,
                ])
            }
        }
        guard !results.isEmpty,
              let data = try? JSONSerialization.data(withJSONObject: results)
        else { return nil }
        return String(data: data, encoding: .utf8)
    }

    private static func parseTranslateReply(raw: String) -> String? {
        if let obj = extractJSONObject(from: raw),
           let sentence = (obj["sentence"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines),
           !sentence.isEmpty {
            return sentence
        }
        let plain = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        return plain.isEmpty ? nil : plain
    }

    // MARK: - 提示词（与 crates/qingjian-predict 一致）

    private static let composeSystemPrompt = """
    你是一个拼音输入法的云端联想引擎。用户正在打拼音，还没选词。你会收到一段 JSON：letters（用户实际敲的字母，可能有错字、漏字、多字）、pinyin（输入法切分，' 分隔音节）、syllables、before / after（当前光标前后文本）、local_sentence、local_candidates、max_items、want_sentence。
    请只根据 letters 与 before / after 独立判断用户想打什么，不要照抄 local_candidates。
    输出 JSON：{"words": [{"text": "…", "pinyin": "…"}], "sentence": "…" 或 null}
    words：0 到 max_items 个，按可能性排序；pinyin 给该词正确全拼，音节间空格，字数等于音节数；只给真实存在的词，不要生造。
    sentence：want_sentence 为 true 时给一条替换这段拼音的自然完整表达（不要抄 before）；false 时给 null。不解释。
    """

    private static let questionSystemPrompt = """
    你是一个拼音输入法的问字助手。用户以 ? 开头用拼音敲了一个问题，你会收到 JSON：letters、pinyin、question、max_items。
    只给答案，不要把问题本身当作答案。
    输出 JSON：{"answers": [{"text": "…", "pinyin": "…"}]}
    answers：1 到 max_items 个，text 是能直接上屏的字、词或短答案；pinyin 是带声调拼音，非中文留空。
    """

    private static let translateSystemPrompt = """
    你是一个输入法的翻译助手。你会收到 JSON：text（原文）、target_language（zh/en/ja/es/vi/de），以及可选的 source_language。
    把 text 完整自然地译成目标语言，保留语气、换行与标点习惯；若同时给出 source_language 且原文已是 target_language，则改译成 source_language。
    不要解释、不要加引号、不要加前缀。输出 JSON：{"sentence": "译文"}
    """

    private static func glossSystemPrompt(language: String) -> String {
        switch language {
        case "ja":
            return """
            你是汉日词典编纂者。给输入 JSON {"words":[...]} 中的每个中文词写最简短的日文对应词。
            规则：pos 为 n./v./adj./adv./pron./prep./conj./num./m./part./int./phr. 之一；senses 1-2 条，含 t（通常写法）与 r（平假名/片假名读音）。
            输出严格 JSON：{"items":[{"w":"开发","pos":"v.","senses":[{"t":"開発する","r":"かいはつする"}]}]}
            """
        case "es":
            return """
            你是汉西词典编纂者。给输入 JSON {"words":[...]} 中的每个中文词写最简短的西班牙文对应词（1-2 条，动词原形，名词单数）。
            输出严格 JSON：{"items":[{"w":"开发","pos":"v.","senses":[{"t":"desarrollar"}]}]}
            """
        case "vi":
            return """
            你是汉越词典编纂者。给输入 JSON {"words":[...]} 中的每个中文词写最简短的越南文对应词（1-2 条，带正确变音符）。
            输出严格 JSON：{"items":[{"w":"开发","pos":"v.","senses":[{"t":"phát triển"}]}]}
            """
        case "de":
            return """
            你是汉德词典编纂者。给输入 JSON {"words":[...]} 中的每个中文词写最简短的德文对应词（1-2 条，名词带 der/die/das 且首字母大写）。
            输出严格 JSON：{"items":[{"w":"房子","pos":"n.","senses":[{"t":"das Haus"}]}]}
            """
        default:
            return """
            你是汉英词典编纂者。给输入 JSON {"words":[...]} 中的每个中文词写最简短的英文对应词（1-2 条，每条不超过 3 个词，动词原形，名词单数）。
            输出严格 JSON：{"items":[{"w":"开发","pos":"v.","senses":[{"t":"develop"},{"t":"exploit"}]}]}
            """
        }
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
