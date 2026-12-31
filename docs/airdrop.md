# Smooth 0.7.3 · 隔空投送 / AirDrop

## 首次使用

Smooth 主程序可以单独使用。应用内更新只更新主程序。已有兼容的 SmoothAirDropRadio 服务时请跳过安装，保持 Smooth 普通权限运行。无线扩展仅面向 Windows x64、RTL8852CE 和已在 DriverStore 中受信任的匹配代理驱动，要求标准 Windows 与 Program Files 路径。ARM64 主程序不附带无线扩展。

1. 从[正式发布页](https://github.com/SharkChili77/smooth/releases/tag/v0.7.3)下载 Smooth-Custom-0.7.3-Win64.zip，使用 `Get-FileHash` 比对 SHA256SUMS.txt，解压到自己的本地文件夹。
2. 准备与 [NekoDrop 3.8.5](https://github.com/zheznanohana/nekodrop/releases/tag/v3.8.5) 匹配的官方运行时。安装脚本默认读取 `C:\Program Files\nekodrop`，也可将下方列出的三个文件按原目录结构放入解压后的 `AirDrop\runtime`。确认无线网卡和系统已有受信任的代理驱动。请勿关闭驱动签名检查或另行信任不明证书。扩展不安装驱动，第三方运行时及其安装要求由原项目提供。
3. 结束传输，恢复 Wi-Fi，退出 Smooth 和使用同一无线网卡的其他程序。进入解压后的 AirDrop 目录，在普通权限的 64 位 Windows PowerShell 5.1 中执行 `.\Install-SmoothAirDrop.ps1 -Check`。如果校验失败，停止安装。请遵守本机脚本策略。
4. 使用运行 Smooth 的同一个本地管理员账户，在 Windows 中确认一次管理员授权，打开无配置文件的 64 位 Windows PowerShell 5.1，进入同一目录并执行 `.\Install-SmoothAirDrop.ps1`。安装器拒绝覆盖已有服务。关闭管理员窗口，正常启动 smooth.exe。
5. 拖近胶囊，松手后点选设备。收到请求时可接受或拒绝。默认接收目录为 Downloads\AirDrop，可从详情页更改。有线联网时默认尝试常驻，无线网卡被占用时不能同时通过它上网。手动恢复 Wi-Fi 或正常退出可归还网卡。只有 Wi-Fi 时请先准备备用连接。

## First use

The in-app updater replaces only Smooth. Skip installation if a compatible SmoothAirDropRadio service is present. The optional add-on requires x64 Windows with standard system paths, an RTL8852CE and a matching trusted proxy already staged in DriverStore. The ARM64 app does not include this add-on.

1. Download Smooth-Custom-0.7.3-Win64.zip from the [release](https://github.com/SharkChili77/smooth/releases/tag/v0.7.3). Verify its SHA-256 against SHA256SUMS.txt and extract it locally.
2. Supply the official [NekoDrop 3.8.5](https://github.com/zheznanohana/nekodrop/releases/tag/v3.8.5) runtime files below in their default location under `C:\Program Files\nekodrop` or under `AirDrop\runtime` in the extracted package. External software has its own prerequisites. No drivers are installed by this package. Keep signature enforcement enabled.
3. Finish transfers, restore Wi-Fi, and close Smooth and any competing radio software. From the extracted AirDrop directory, run `.\Install-SmoothAirDrop.ps1 -Check` in unelevated 64-bit Windows PowerShell 5.1. Stop on any error. Respect local script execution policy.
4. Open 64-bit Windows PowerShell 5.1 without profiles as administrator under the same account that runs Smooth. Approve the Windows prompt once. In the same directory run `.\Install-SmoothAirDrop.ps1`. Existing services are never overwritten. Close the administrator window and start smooth.exe normally.
5. Drop files, then choose a device to send. Accept or decline incoming requests and change the Downloads\AirDrop destination in the panel. Ethernet enables resident mode by default. Wi-Fi on the selected adapter is unavailable while in use. Restore Wi-Fi or exit normally to release it.

## 组件和权限 / Components and permissions

- `radio\nekodrop-radio-rtl.exe`
- `awdl\awdld.exe`
- `awdl\wintun.dll`

安装器只复制通过固定哈希校验的三个文件及守护程序。按需启动的 LocalSystem 服务只负责无线网卡，文件读写由普通用户进程处理。服务会为受保护的守护程序配置入站防火墙规则。若需回退主程序，请先结束传输、归还网卡并正常退出，然后恢复原有 EXE。服务不会随主程序回退自动删除。

The installer verifies fixed hashes for the three files and the companion. The demand-start LocalSystem service handles the radio and configures an inbound firewall rule for the protected executable. Files are handled under the interactive account. To roll back Smooth, finish transfers, restore Wi-Fi, quit normally and restore the previous EXE. This leaves the service installed.

[配套程序来源与许可 / Companion provenance and licenses](https://github.com/SharkChili77/smooth/blob/v0.7.3/extras/airdrop/NOTICE.md)
