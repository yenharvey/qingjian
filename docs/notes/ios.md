# iOS 工程要点

`apps/ios` 的工程结构与本机构建。键盘与面板本身在 `crates/qingjian-mobile`，设计见 [design/mobile-ui.md](../design/mobile-ui.md)。

## 工程结构

- 两个 target：`QingjianIOS`（宿主 App）与 `QingjianKeyboard`（键盘扩展，嵌在宿主里）。
- Xcode 工程用文件夹同步组：`App/` 进宿主，`KeyboardExtension/` 进扩展，`Shared/` 两边都进。新文件放进对应目录就会编进去，不用改 `project.pbxproj`。
- 不该进某个 target 的文件记在该目录的例外表里（Xcode 的 Target Membership）：各自的 `Info.plist`、entitlements、桥接头文件，以及 `Shared/` 里只给宿主用的 `M1BenchRunner.swift`。`Shared/` 里再加只给宿主用的文件，要同样从 `QingjianKeyboard` 去掉。
- `Resources/Data` 是文件夹引用，整个目录原样拷进扩展，由扩展只读 mmap。

## 本机构建

1. `./build-rust.sh`：编两份 `qingjian-mobile` 静态库到 `RustBridge/`，扩展用不联网的一份，宿主用带 `host-services` 特性的一份；头文件一起拷过去。
2. `./prepare-data.sh`：把 `data/generated` 里的词库、语言模型与释义表拷进 `Resources/Data/`。
3. Xcode 打开 `QingjianIOS.xcodeproj` 编 `QingjianIOS`；命令行只验编译时：
   `xcodebuild -project QingjianIOS.xcodeproj -scheme QingjianIOS -destination generic/platform=iOS CODE_SIGNING_ALLOWED=NO build`。

`RustBridge/` 的库与头文件、`Resources/Data/` 都不进库。
