/**
 * Tauri command 薄封装（唯一合法入口）。
 * 与 src-tauri/src/commands.rs 中注册的命令一一对应；
 * 按领域拆分为 types / core / format / settings / desktop / files 子模块，
 * 并由此入口统一重导出以保持既有 `@/lib/tauri` 导入路径零破坏。
 */

export * from "./types";
export * from "./core";
export * from "./format";
export * from "./settings";
export * from "./desktop";
export * from "./files";
