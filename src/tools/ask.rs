//! ask_user 反问工具：模型信息不足/有歧义时向用户发起表单反问。
//! execute 永远不会被走到——agent 循环在 BeforeToolCall 阶段拦截该工具名，
//! 走交互挂起（permission::register, kind=ask）等用户应答，应答文本作为工具结果回注。

use async_trait::async_trait;
use serde_json::{Map, Value};

use super::{FunctionTool, Parameter};

pub struct AskUserTool;

#[async_trait]
impl FunctionTool for AskUserTool {
    fn name(&self) -> &str {
        "ask_user"
    }
    fn description(&self) -> &str {
        "向用户发起反问（表单卡）。信息不足、需求有歧义、或存在多个合理做法需要用户拍板时调用：question 写清问题（一句话），options 给 2~4 个候选选项（JSON 数组，每个 ≤20 字）。用户的选择或自定义答复将作为本工具的结果返回。不要滥用：信息已足够时直接干活，不要反问。"
    }
    fn parameters(&self) -> Vec<Parameter> {
        vec![
            Parameter::new("question", "要问用户的问题（一句话）", "string", true),
            Parameter::new("options", "候选选项 JSON 数组，2~4 个，如 [\"方案A\",\"方案B\"]", "array", true),
        ]
    }
    /// 反问是信息收集不是写操作：只读问答模式下同样可用，权限档不门控
    fn is_read_only(&self) -> bool {
        true
    }
    async fn execute(&self, _args: &Map<String, Value>) -> String {
        "错误：ask_user 应由交互挂起处理，不应真实执行".into()
    }
}
