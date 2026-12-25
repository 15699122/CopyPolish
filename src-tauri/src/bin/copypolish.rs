use chinese_copywriting_formatter_lib::cli;

fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        println!("{}", cli::usage_cli());
        return std::process::ExitCode::SUCCESS;
    }

    let parsed = match cli::parse(&args) {
        Ok(parsed) => parsed,
        Err(error) => {
            eprintln!("文案净排：{error}\n\n{}", cli::usage_cli());
            return std::process::ExitCode::from(cli::EXIT_ERROR as u8);
        }
    };

    if parsed.help {
        println!("{}", cli::usage_cli());
        return std::process::ExitCode::SUCCESS;
    }

    if !parsed.wants_non_interactive() {
        eprintln!(
            "文案净排：未指定输入来源或查询参数（独立 CLI 不包含交互式 TUI，如需终端界面请使用 copypolish-tui）。\n\n{}",
            cli::usage_cli()
        );
        return std::process::ExitCode::from(cli::EXIT_ERROR as u8);
    }

    std::process::ExitCode::from(cli::run_non_interactive(&parsed) as u8)
}
