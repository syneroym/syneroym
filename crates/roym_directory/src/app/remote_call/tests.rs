use super::check_answer_cap;

#[test]
fn cap_check_accepts_at_limit_and_refuses_one_byte_over() {
    let exact = "x".repeat(16);
    assert!(check_answer_cap(&exact, 16, "source-answer-too-large", "too large").is_ok());

    let over = "x".repeat(17);
    let err = check_answer_cap(&over, 16, "source-answer-too-large", "too large").unwrap_err();
    let rpc_err = err.error.expect("error body");
    assert_eq!(rpc_err.code, -32602);
    let data = rpc_err.data.expect("data");
    assert_eq!(data["code"], "source-answer-too-large");
    assert_eq!(data["bytes"], 17);
    assert_eq!(data["cap"], 16);
}
