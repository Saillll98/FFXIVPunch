# Changelog

所有对 **FFXIVPunch** 的重要变更都将记录在此文件中。

本格式基于 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)，并遵循 [语义化版本](https://semver.org/lang/zh-CN/)。

## [Unreleased]

### Added
- 初始化 FFXIVPunch v0.1.0 开源项目结构（Tauri 2 + Rust + Vue 3 + TypeScript + Tailwind CSS）。
- 实现零侵入 Win32 进程监控（默认监测 `ffxiv_dx11.exe` / `ffxiv.exe`）、30 秒心跳落盘与异常崩溃自动恢复。
- 实现 Windows 休眠/睡眠/关机事件监听自动结算下线，以及系统托盘常驻与开机静默自启。
- 实现可自定义每日打卡分界时间（默认凌晨 `04:00`）的动态逻辑日切分、跨分界线拆分展示与重叠区间去重算法。
- 实现打卡记录（含手动补卡/编辑/删除/备注）、工时记录、月度热力图日历与五大设置模块。
- 支持每日工时提醒（Windows 原生 Toast 通知，当日防重复提醒）。
- 支持 JSON / CSV 数据导入（含预览校验与合并/覆盖策略）与数据导出、数据缓存目录安全迁移。
- 支持角色 ID、头像裁剪上传、浅色/深色/跟随系统主题以及自定义背景图片（含透明度与毛玻璃模糊调节）。
