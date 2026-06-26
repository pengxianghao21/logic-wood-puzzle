# TODO - 遗留待办

## 已知问题

- [x] ~~CJK 字体回退：当系统无对应 CJK 字体时，中文显示为方块~~ — 自动检测 CJK 字体可用性，无 CJK 时自动切换英文界面
- [x] ~~`ALL_BLOCK_TYPES` 常量未使用（编译警告）~~ — 已限定为 `#[cfg(test)]`

## 功能增强

- [x] ~~撤销/重做功能 (Ctrl+Z / Ctrl+Shift+Z)~~ — 已实现，支持键盘快捷键和按钮
- [x] ~~计时器和最佳成绩记录~~ — 已实现，每模式记录最佳时间并持久化
- [x] ~~音效反馈（放置成功、放置失败、胜利）~~ — 基于 rodio 程序合成正弦波音效，无需外部音频文件
- [x] ~~积木拖拽时的阴影/投影效果~~ — 已添加 3px 偏移投影
- [x] ~~更多阶梯闯关关卡~~ — 已添加 Level4 (6x10) 和 Level5 (6x11)
- [x] ~~游戏状态持久化（保存/加载进度）~~ — 已实现 JSON 存档，退出时自动保存，主菜单可继续
- [x] ~~多语言支持（英文界面）~~ — 已实现中英文切换，无 CJK 字体时自动英文
- [x] ~~音量控制：添加音效开关~~ — 已实现音效开关按钮
- [x] ~~积木计数器：显示已放置/剩余积木数量和面积~~ — 已实现，显示在信息栏
- [x] ~~难度统计：记录每关尝试次数、使用提示次数~~ — 已实现，显示在信息栏
- [x] ~~键盘快捷键帮助面板：按 H 弹出快捷键说明~~ — 已实现
- [x] ~~创意模式：自由拼图造型（说明书中的机器人、小花等图案）~~ — 已实现 5 种预设图案（机器人、小花、火箭、爱心、小屋）
- [x] ~~动画效果：积木放置成功时的微弹动画、胜利时的庆祝粒子效果~~ — 已实现放置微弹 + 胜利粒子
- [x] ~~game.rs 模块拆分~~ — 拆分为 game/ 目录（mod/state/i18n/persistence/creative/animation 6 个子模块）
- [x] ~~i18n 类型安全化~~ — 字符串 key 改为 I18nKey enum，编译期检查
- [x] ~~分层提示系统~~ — 连续点击提示按钮逐级提升（区域→类型→位置）
- [x] ~~新手教程~~ — 首次启动显示 5 步引导（拖拽→旋转→移除→提示→开始）
- [x] ~~UI 简化 + 图标~~ — 主工具栏 4 个按钮（撤销/重做/提示/设置），次要功能收入可折叠设置面板
- [x] ~~游戏时长提醒~~ — 每 30 分钟弹出休息提醒弹窗
- [x] ~~subscription 互斥修复~~ — 统一 Tick 消息，动画期间 timer 继续更新
- [x] ~~GameMode/LadderLevel derive Copy~~ — 避免不必要的 clone

## 平台适配

- [x] ~~Windows 支持（字体加载路径）~~ — 已添加 msyh/simsun/simhei 路径
- [x] ~~CI 更新：添加 libasound2-dev 依赖（rodio/cpal 在 Linux 需要 ALSA）~~ — 已更新 .github/workflows/ci.yml
- [x] ~~Linux 实际验证~~ — CI linux-smoke job 在 xvfb + PulseAudio + lavapipe 下验证启动不崩溃
- [x] ~~打包为 macOS .app bundle~~ — scripts/build-macos-app.sh 生成无签名 .app
- [x] ~~打包为 .deb / .rpm / AppImage~~ — cargo-deb + fpm(deb→rpm) + linuxdeploy，CI release job 上传全部产物

## 代码质量

- [x] ~~消除 clippy 警告~~ — 零警告
- [x] ~~添加 CI/CD (GitHub Actions)~~ — .github/workflows/ci.yml
- [x] ~~添加 rustfmt 配置~~ — rustfmt.toml
- [x] ~~求解器性能优化（大底盘求解较慢）~~ — 位图底盘 (u128) + 预计算放置方案 + 最受约束优先排序
- [x] ~~UI 模块拆分（draw 函数过长，考虑拆分为子模块）~~ — 绘制函数拆分到 ui/draw.rs 子模块
- [x] ~~事件处理拆分：将 canvas event handler 提取到 ui/event.rs 子模块~~ — 已完成
- [x] ~~更新 README：项目结构、测试数量、新功能说明~~ — 已完成
- [x] ~~game.rs 模块拆分后更新 README/设计文档~~ — 已同步更新项目结构和功能描述
