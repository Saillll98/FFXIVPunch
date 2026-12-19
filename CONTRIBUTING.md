# 贡献指南 (Contributing to FFXIVPunch)

感谢您关注 **FFXIVPunch**！欢迎任何形式的贡献，包括报告 BUG、提出功能建议、完善文档或提交代码 PR。

## 开发环境准备（Windows 10 / 11）

1. **Node.js** `>= 20`（推荐 22+）
2. **Rust 工具链**（通过 [rustup](https://rustup.rs/) 安装，包含 `rustc` 与 `cargo`）
3. **Visual Studio C++ Build Tools**（勾选“使用 C++ 的桌面开发”工作负载）
4. **Microsoft Edge WebView2**（Win11 内置，Win10 通常已随系统更新内置）

## 本地运行与测试

```bash
# 1. 安装前端依赖
npm install

# 2. 启动桌面应用开发模式（前端热更新 + Rust 自动编译）
npm run tauri dev

# 3. 仅预览前端 UI（浏览器 Mock 模式）
npm run dev

# 4. 运行前端单元测试与类型检查
npm run typecheck
npm run test

# 5. 运行 Rust 后端单元测试
cd src-tauri && cargo test

# 6. 构建 Windows 安装包（NSIS / MSI）
npm run tauri build
```

## 提交规范

请遵循 [Conventional Commits](https://www.conventionalcommits.org/zh-hans/) 约定：
- `feat:` 新功能
- `fix:` 修复缺陷
- `docs:` 文档更新
- `refactor:` 代码重构
- `test:` 测试相关
- `chore:` 构建流程或辅助工具变动
