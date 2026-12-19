# FFXIVPunch

<p align="center">
  <strong>轻量、零侵入的《最终幻想14》Windows 上班打卡与游戏时长统计工具</strong>
</p>

<p align="center">
  <a href="./README_EN.md">English</a> ·
  <a href="./CONTRIBUTING.md">贡献指南</a> ·
  <a href="./CHANGELOG.md">更新日志</a>
</p>

---

## 核心特性

- **零侵入自动打卡**：基于 Win32 标准只读进程接口监测 `ffxiv_dx11.exe` / `ffxiv.exe`（排除启动器），绝不注入 DLL、不读取游戏内存，无需管理员权限，全面兼容国服（官服 / WeGame）与国际服。
- **高可靠异常保护**：每 30 秒心跳落盘（SQLite WAL 模式），系统蓝屏/断电重启后自动恢复会话；监听 Windows 休眠/睡眠/关机事件自动结算下线；支持双开去重与系统托盘开机静默常驻。
- **自定义每日打卡分界时间**：默认凌晨 `04:00` 分界，熬夜打本自然归属前一天；跨分界线会话按分界点动态拆分展示，修改分界时间后历史统计无损实时重算。
- **多维工时视图**：
  - **打卡记录**：完整登录/登出流水、支持手动补卡、编辑、删除与备注。
  - **工时记录**：每日最早登录、最晚下线、当日登录时长与登录次数汇总。
  - **月度日历**：直观展示每日登录时长的月历热力图，点击任意日期可查看明细与快捷补卡。
- **贴心工时提醒**：可自定义单日提醒阈值，当日首次超时通过 Windows 原生通知提醒一次。
- **高自由度个性化**：支持设置角色 ID、1:1 裁剪上传头像、浅色/深色/跟随系统主题，以及自定义背景图片（支持调节透明度与毛玻璃模糊度）。
- **开放的数据管理**：支持 JSON / CSV 数据导入（预览校验 + 合并/覆盖）与导出，支持自定义与安全迁移数据缓存目录。

## 技术栈

- **桌面容器与后端**：[Tauri 2](https://v2.tauri.app/) + Rust (`rusqlite` + `windows-rs`)
- **前端界面**：Vue 3 + TypeScript + Vite + Tailwind CSS + Pinia

## 快速开发与构建

请参阅 [CONTRIBUTING.md](./CONTRIBUTING.md) 了解完整的 Windows 环境准备与构建命令：

```bash
npm install
npm run tauri dev
```

## 开源协议

本项目基于 [MIT License](./LICENSE) 开源。
