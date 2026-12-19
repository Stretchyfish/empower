use empower_engine::assets::{ASSET_FOLDER_ASSET_ID, AssetKind};
use empower_engine::executor::{Executor, ExecutorSettings};
use empower_engine::node_graph::node::node_kind::{
    BranchNode, FormulaNode, LoopNode, NumberNode, PrintNode, ReadFileNode, SubGraphNode, TextNode,
};
use empower_engine::project::ProjectState;
use empower_engine::{
    self,
    compiler::{CompileSettings, compile},
    value::Value,
};

#[test]
fn print_executed_test() {
    let mut project = empower_engine::project::Project::new();

    {
        let entry_node_graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();

        let start_node_handle = entry_node_graph.get_node_handle(entry_node_graph.start_node_key);
        let print_node_handle = entry_node_graph.add_node(PrintNode, None);

        // @TODO, check the results
        let _ = entry_node_graph.add_connection(
            &start_node_handle.output_port_keys[0],
            &print_node_handle.input_port_keys[0],
        );
    }

    let compile_result = compile(&mut project, &CompileSettings::new()).unwrap();
    let program = compile_result.program;

    let mut executor = Executor::new(program, ExecutorSettings::new());

    let mut outputs = Vec::new();

    while executor.is_running() {
        let executor_outputs = executor.run(None);
        outputs.extend(executor_outputs.outputs);
    }

    assert_eq!(outputs[0], 0.to_string());
}

#[test]
fn read_json_asset_and_print_unsaved_text() {
    let mut project = empower_engine::project::Project::new();
    let asset_id = project
        .assets
        .create_asset(Some(ASSET_FOLDER_ASSET_ID), AssetKind::Json, "test")
        .unwrap();
    project
        .assets
        .loaded_assets
        .loaded_json
        .insert(asset_id, "hello world".to_string());

    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let read = graph.add_node(ReadFileNode::asset(Some(asset_id)), None);
        let print = graph.add_node(PrintNode, None);

        graph
            .add_connection(&start.output_port_keys[0], &read.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&read.output_port_keys[0], &print.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&read.output_port_keys[1], &print.input_port_keys[1])
            .unwrap();
    }

    let program = compile(&mut project, &CompileSettings::new())
        .unwrap()
        .program;
    let mut executor = Executor::new(program, ExecutorSettings::new());

    let mut output = Vec::new();
    while executor.is_running() {
        output.extend(executor.run(None).outputs);
    }

    assert_eq!(output, vec!["hello world"]);
}

#[test]
fn read_global_file_and_print_text() {
    let path =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/read_file.txt");

    let mut project = empower_engine::project::Project::new();
    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let read = graph.add_node(
            ReadFileNode::global_path(path.to_string_lossy().to_string()),
            None,
        );
        let print = graph.add_node(PrintNode, None);

        graph
            .add_connection(&start.output_port_keys[0], &read.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&read.output_port_keys[0], &print.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&read.output_port_keys[1], &print.input_port_keys[1])
            .unwrap();
    }

    let program = compile(&mut project, &CompileSettings::new())
        .unwrap()
        .program;
    let mut executor = Executor::new(program, ExecutorSettings::new());

    let mut output = Vec::new();
    while executor.is_running() {
        output.extend(executor.run(None).outputs);
    }

    assert_eq!(output, vec![include_str!("fixtures/read_file.txt")]);
}

#[test]
fn read_relative_file_and_print_text() {
    let mut project = empower_engine::project::Project::new();
    // Point the test project at the existing fixture directory without writing a project to disk.
    project.state = ProjectState::Saved(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")));

    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let read = graph.add_node(
            ReadFileNode::relative_path("tests/fixtures/read_file.txt".to_string()),
            None,
        );
        let print = graph.add_node(PrintNode, None);

        graph
            .add_connection(&start.output_port_keys[0], &read.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&read.output_port_keys[0], &print.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&read.output_port_keys[1], &print.input_port_keys[1])
            .unwrap();
    }

    let program = compile(&mut project, &CompileSettings::new())
        .unwrap()
        .program;
    let mut executor = Executor::new(program, ExecutorSettings::new());

    let mut output = Vec::new();
    while executor.is_running() {
        output.extend(executor.run(None).outputs);
    }

    assert_eq!(output, vec!["hello world\n"]);
}

#[test]
fn relative_file_requires_saved_project() {
    let mut project = empower_engine::project::Project::new();
    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let read = graph.add_node(
            ReadFileNode::relative_path("tests/fixtures/read_file.txt".to_string()),
            None,
        );
        graph
            .add_connection(&start.output_port_keys[0], &read.input_port_keys[0])
            .unwrap();
    }

    let result = compile(&mut project, &CompileSettings::new());
    assert_eq!(
        result.err().unwrap(),
        "Save the project before reading a relative path"
    );
}

#[test]
fn true_branch_executed_test() {
    let mut project = empower_engine::project::Project::new();

    {
        let entry_node_graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();

        let start_node_handle = entry_node_graph.get_node_handle(entry_node_graph.start_node_key);
        let branch_node_handle = entry_node_graph.add_node(BranchNode, None);
        let print_node_1_handle = entry_node_graph.add_node(PrintNode, None);
        let print_node_2_handle = entry_node_graph.add_node(PrintNode, None);

        // @TODO, check the results
        let _ = entry_node_graph.add_connection(
            &start_node_handle.output_port_keys[0],
            &branch_node_handle.input_port_keys[0],
        );
        let _ = entry_node_graph.add_connection(
            &branch_node_handle.output_port_keys[0],
            &print_node_1_handle.input_port_keys[0],
        );
        let _ = entry_node_graph.add_connection(
            &branch_node_handle.output_port_keys[1],
            &print_node_2_handle.input_port_keys[0],
        );

        let _ = entry_node_graph
            .set_port_value(branch_node_handle.input_port_keys[1], Value::Bool(true));
        let _ = entry_node_graph
            .set_port_value(print_node_1_handle.input_port_keys[1], Value::Integer(1));
        let _ = entry_node_graph
            .set_port_value(print_node_2_handle.input_port_keys[1], Value::Integer(2));
    }

    let compile_result = compile(&mut project, &CompileSettings::new()).unwrap();
    let program = compile_result.program;

    let _ = program.compiled_graphs.get(&project.entry_graph).unwrap();

    let mut executor = Executor::new(program, ExecutorSettings::new());

    let mut output = Vec::new();

    while executor.is_running() {
        let executor_outputs = executor.run(None);
        output.extend(executor_outputs.outputs);
    }

    assert_eq!(output[0], 1.to_string()); // True branch output
}

#[test]
fn false_branch_executed_test() {
    let mut project = empower_engine::project::Project::new();

    {
        let entry_node_graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();

        let start_node_handle = entry_node_graph.get_node_handle(entry_node_graph.start_node_key);
        let branch_node_handle = entry_node_graph.add_node(BranchNode, None);
        let print_node_1_handle = entry_node_graph.add_node(PrintNode, None);
        let print_node_2_handle = entry_node_graph.add_node(PrintNode, None);

        // @TODO, check the results
        let _ = entry_node_graph.add_connection(
            &start_node_handle.output_port_keys[0],
            &branch_node_handle.input_port_keys[0],
        );
        let _ = entry_node_graph.add_connection(
            &branch_node_handle.output_port_keys[0],
            &print_node_1_handle.input_port_keys[0],
        );
        let _ = entry_node_graph.add_connection(
            &branch_node_handle.output_port_keys[1],
            &print_node_2_handle.input_port_keys[0],
        );

        let _ = entry_node_graph
            .set_port_value(branch_node_handle.input_port_keys[1], Value::Bool(false));
        let _ = entry_node_graph
            .set_port_value(print_node_1_handle.input_port_keys[1], Value::Integer(1));
        let _ = entry_node_graph
            .set_port_value(print_node_2_handle.input_port_keys[1], Value::Integer(2));
    }

    let compile_result = compile(&mut project, &CompileSettings::new()).unwrap();
    let program = compile_result.program;

    let _ = program.compiled_graphs.get(&project.entry_graph).unwrap();

    let mut executor = Executor::new(program, ExecutorSettings::new());

    let mut output = Vec::new();
    while executor.is_running() {
        let executor_outputs = executor.run(None);
        output.extend(executor_outputs.outputs);
    }

    assert_eq!(output[0], 2.to_string()); // False branch output
}

#[test]
fn forever_loop_execution_test() {
    let mut project = empower_engine::project::Project::new();

    {
        let entry_node_graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();

        let start_node_handle = entry_node_graph.get_node_handle(entry_node_graph.start_node_key);
        let loop_node_handle = entry_node_graph.add_node(LoopNode::forever(), None);
        let print_node_handle = entry_node_graph.add_node(PrintNode, None);

        // @TODO, check the results
        let _ = entry_node_graph.add_connection(
            &start_node_handle.output_port_keys[0],
            &loop_node_handle.input_port_keys[0],
        );
        let _ = entry_node_graph.add_connection(
            &loop_node_handle.output_port_keys[0],
            &print_node_handle.input_port_keys[0],
        );
    }

    let compile_result = compile(&mut project, &CompileSettings::new()).unwrap();
    let program = compile_result.program;

    let _ = program.compiled_graphs.get(&project.entry_graph).unwrap();

    let mut executor = Executor::new(program, ExecutorSettings::new());

    let mut output = Vec::new();
    for _ in 0..30
    // Limited in runs due to running "forever" (SetConst, Print, Jump, Return), 3x10 instructions
    {
        let executor_outputs = executor.run(None);
        output.extend(executor_outputs.outputs);
    }

    assert_eq!(output[0], 0.to_string()); // Testing that there is 10 outputs (could be written better)
    assert_eq!(output[1], 0.to_string());
    assert_eq!(output[2], 0.to_string());
    assert_eq!(output[3], 0.to_string());
    assert_eq!(output[4], 0.to_string());
    assert_eq!(output[5], 0.to_string());
    assert_eq!(output[6], 0.to_string());
    assert_eq!(output[7], 0.to_string());
    assert_eq!(output[8], 0.to_string());
    assert_eq!(output[9], 0.to_string());
}

#[test]
fn ranged_loop_execution_test() {
    let mut project = empower_engine::project::Project::new();

    {
        let entry_node_graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();

        let start_node_handle = entry_node_graph.get_node_handle(entry_node_graph.start_node_key);
        let loop_node_handle = entry_node_graph.add_node(LoopNode::ranged(), None);
        let print_node_handle = entry_node_graph.add_node(PrintNode, None);

        // @TODO, check the results
        let _ = entry_node_graph.add_connection(
            &start_node_handle.output_port_keys[0],
            &loop_node_handle.input_port_keys[0],
        );
        let _ = entry_node_graph.add_connection(
            &loop_node_handle.output_port_keys[0],
            &print_node_handle.input_port_keys[0],
        );
        let _ = entry_node_graph.add_connection(
            &loop_node_handle.output_port_keys[2],
            &print_node_handle.input_port_keys[1],
        );
    }

    let compile_result = compile(&mut project, &CompileSettings::new()).unwrap();
    let program = compile_result.program;

    let _ = program.compiled_graphs.get(&project.entry_graph).unwrap();

    let mut executor = Executor::new(program, ExecutorSettings::new());

    let mut output = Vec::new();
    while executor.is_running() {
        let executor_outputs = executor.run(None);
        output.extend(executor_outputs.outputs);
    }

    assert_eq!(output[0], 0.to_string()); // Testing that there is 10 outputs (could be written better)
    assert_eq!(output[1], 1.to_string());
    assert_eq!(output[2], 2.to_string());
    assert_eq!(output[3], 3.to_string());
    assert_eq!(output[4], 4.to_string());
    assert_eq!(output[5], 5.to_string());
    assert_eq!(output[6], 6.to_string());
    assert_eq!(output[7], 7.to_string());
    assert_eq!(output[8], 8.to_string());
    assert_eq!(output[9], 9.to_string());
}

#[test]
fn sub_graph_execution_test() {
    let mut project = empower_engine::project::Project::new();

    {
        let function_asset_creation_result =
            project
                .assets
                .create_asset(None, AssetKind::NodeGraph, "function");
        let function_graph_id = function_asset_creation_result.unwrap();

        let subgraph_node = {
            let function_graph = project
                .assets
                .get_node_graph_mut(&function_graph_id)
                .unwrap();
            let print_node_handle = function_graph.add_node(PrintNode, None);

            let start_node_handle = function_graph.get_node_handle(function_graph.start_node_key);
            let _ = function_graph.add_connection(
                &start_node_handle.output_port_keys[0],
                &print_node_handle.input_port_keys[0],
            );

            SubGraphNode::from(function_graph_id, function_graph)
        };

        let entry_node_graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();

        let start_node_handle = entry_node_graph.get_node_handle(entry_node_graph.start_node_key);
        let subgraph_node_handle = entry_node_graph.add_node(subgraph_node, None);

        // @TODO, check the results
        let _ = entry_node_graph.add_connection(
            &start_node_handle.output_port_keys[0],
            &subgraph_node_handle.input_port_keys[0],
        );
    }

    let compile_result = compile(&mut project, &CompileSettings::new()).unwrap();
    let program = compile_result.program;

    let _ = program.compiled_graphs.get(&project.entry_graph).unwrap();

    let mut executor = Executor::new(program, ExecutorSettings::new());

    let mut output = Vec::new();
    while executor.is_running() {
        let executor_outputs = executor.run(None);
        output.extend(executor_outputs.outputs);
    }

    assert_eq!(output[0], 0.to_string());
}

#[test]
fn number_node_executes_integer_and_float_values() {
    let mut project = empower_engine::project::Project::new();
    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let int_node = graph.add_node(NumberNode::from_raw("40"), None);
        let float_node = graph.add_node(NumberNode::from_raw("2.5"), None);
        let formula = graph.add_node(FormulaNode::from_expression("a + b"), None);
        let print = graph.add_node(PrintNode, None);

        graph
            .add_connection(&start.output_port_keys[0], &print.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&int_node.output_port_keys[0], &formula.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&float_node.output_port_keys[0], &formula.input_port_keys[1])
            .unwrap();
        graph
            .add_connection(&formula.output_port_keys[0], &print.input_port_keys[1])
            .unwrap();
    }

    let program = compile(&mut project, &CompileSettings::new())
        .unwrap()
        .program;
    let mut executor = Executor::new(program, ExecutorSettings::new());

    let mut output = Vec::new();
    while executor.is_running() {
        output.extend(executor.run(None).outputs);
    }

    assert_eq!(output, vec!["42.5"]);
}

#[test]
fn text_node_executes_and_prints_value() {
    let mut project = empower_engine::project::Project::new();
    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let text_node = graph.add_node(TextNode::from_text("hello empower"), None);
        let print = graph.add_node(PrintNode, None);

        graph
            .add_connection(&start.output_port_keys[0], &print.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&text_node.output_port_keys[0], &print.input_port_keys[1])
            .unwrap();
    }

    let program = compile(&mut project, &CompileSettings::new())
        .unwrap()
        .program;
    let mut executor = Executor::new(program, ExecutorSettings::new());

    let mut output = Vec::new();
    while executor.is_running() {
        output.extend(executor.run(None).outputs);
    }

    assert_eq!(output, vec!["hello empower"]);
}
