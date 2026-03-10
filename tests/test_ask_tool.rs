use skryvix_rs::tools::AskTool;
use skryvix_rs::tool::Tool;

#[tokio::test]
async fn test_ask_tool_name() {
    let tool = AskTool::new();
    assert_eq!(tool.name(), "ask");
}

#[tokio::test]
async fn test_ask_tool_description() {
    let tool = AskTool::new();
    let description = tool.description();
    assert!(description.contains("ask"));
    assert!(description.contains("@@@"));
}

#[tokio::test]
async fn test_ask_tool_default() {
    let tool = AskTool::default();
    assert_eq!(tool.name(), "ask");
}