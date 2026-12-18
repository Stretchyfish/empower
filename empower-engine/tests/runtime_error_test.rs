use empower_engine::{
    assets::{ASSET_FOLDER_ASSET_ID, AssetKind, LoadedAssets},
    compiler::{CompileSettings, CompiledGraph, Instruction, Program, compile},
    executor::{Executor, ExecutorSettings, RuntimeError, RuntimeErrorKind},
    node_graph::node::node_kind::{
        FormulaNode, ImageNode, LoopNode, PrintNode, ReadFileNode, SubGraphNode, VisualizeNode,
        WaitNode,
    },
    project::Project,
    value::Value,
};

fn run_until_done(executor: &mut Executor) -> (Vec<String>, Option<RuntimeError>) {
    let mut outputs = Vec::new();
    let mut runtime_error = None;

    while executor.is_running() {
        let output = executor.run(None);
        outputs.extend(output.outputs);
        if let Some(error) = output.error {
            runtime_error = Some(error);
            break;
        }
    }

    (outputs, runtime_error)
}

#[test]
fn formula_division_by_zero_halts_and_traces_to_formula_node() {
    let mut project = Project::new();
    let entry_graph_id = project.entry_graph;
    let formula_node_key;

    {
        let graph = project.assets.get_node_graph_mut(&entry_graph_id).unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let formula = graph.add_node(FormulaNode::from_expression("a / b"), None);
        let print = graph.add_node(PrintNode, None);
        formula_node_key = formula.node_key;

        graph
            .set_port_value(formula.input_port_keys[0], Value::Float(10.0))
            .unwrap();
        graph
            .set_port_value(formula.input_port_keys[1], Value::Float(0.0))
            .unwrap();

        graph
            .add_connection(&start.output_port_keys[0], &print.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&formula.output_port_keys[0], &print.input_port_keys[1])
            .unwrap();
    }

    let compile_result = compile(&mut project, &CompileSettings::new_with_meta()).unwrap();
    let meta = compile_result.meta.unwrap();
    let mut executor = Executor::new(compile_result.program, ExecutorSettings::new());

    let (outputs, error) = run_until_done(&mut executor);
    assert!(outputs.is_empty());
    assert!(!executor.is_running());

    let error = error.expect("division by zero should return a runtime error");
    assert_eq!(executor.last_error(), Some(&error));
    assert_eq!(error.graph_id, entry_graph_id);
    assert!(matches!(error.kind, RuntimeErrorKind::Math(_)));
    assert!(error.message.contains("Division by zero"));

    let traced_node_key = meta
        .trace
        .get(&error.graph_id)
        .and_then(|graph_trace| graph_trace.get(&error.instruction_address))
        .copied();
    assert_eq!(traced_node_key, Some(formula_node_key));
}

#[test]
fn loop_preserves_prior_outputs_before_runtime_error_halts_execution() {
    let mut project = Project::new();
    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let loop_node = graph.add_node(LoopNode::ranged(), None);
        // Fails on iteration i == 2 (divisor becomes 0).
        let formula = graph.add_node(FormulaNode::from_expression("10 / (2 - i)"), None);
        let print = graph.add_node(PrintNode, None);

        graph
            .set_port_value(loop_node.input_port_keys[1], Value::Integer(0))
            .unwrap();
        graph
            .set_port_value(loop_node.input_port_keys[2], Value::Integer(1))
            .unwrap();
        graph
            .set_port_value(loop_node.input_port_keys[3], Value::Integer(4))
            .unwrap();

        graph
            .add_connection(&start.output_port_keys[0], &loop_node.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&loop_node.output_port_keys[0], &print.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&loop_node.output_port_keys[2], &formula.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&formula.output_port_keys[0], &print.input_port_keys[1])
            .unwrap();
    }

    let program = compile(&mut project, &CompileSettings::new())
        .unwrap()
        .program;
    let mut executor = Executor::new(program, ExecutorSettings::new());

    let (outputs, error) = run_until_done(&mut executor);
    assert_eq!(outputs, vec!["5.0", "10.0"]);
    assert!(!executor.is_running());
    assert!(matches!(
        error.expect("expected division by zero").kind,
        RuntimeErrorKind::Math(_)
    ));
}

#[test]
fn negative_wait_duration_returns_invalid_input_error() {
    let mut project = Project::new();
    let entry_graph_id = project.entry_graph;
    let wait_node_key;

    {
        let graph = project.assets.get_node_graph_mut(&entry_graph_id).unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let wait = graph.add_node(WaitNode, None);
        wait_node_key = wait.node_key;

        graph
            .set_port_value(wait.input_port_keys[1], Value::Float(-1.5))
            .unwrap();
        graph
            .add_connection(&start.output_port_keys[0], &wait.input_port_keys[0])
            .unwrap();
    }

    let compile_result = compile(&mut project, &CompileSettings::new_with_meta()).unwrap();
    let meta = compile_result.meta.unwrap();
    let mut executor = Executor::new(compile_result.program, ExecutorSettings::new());

    let (_, error) = run_until_done(&mut executor);
    let error = error.expect("negative wait should fail at runtime");
    assert!(!executor.is_running());
    assert!(matches!(error.kind, RuntimeErrorKind::InvalidInput(_)));

    let traced_node_key = meta
        .trace
        .get(&error.graph_id)
        .and_then(|graph_trace| graph_trace.get(&error.instruction_address))
        .copied();
    assert_eq!(traced_node_key, Some(wait_node_key));
}

#[test]
fn read_missing_file_returns_file_io_runtime_error() {
    let missing_path = std::env::temp_dir().join("empower_definitely_missing_runtime_error.txt");
    let _ = std::fs::remove_file(&missing_path);

    let mut project = Project::new();
    let entry_graph_id = project.entry_graph;
    let read_node_key;

    {
        let graph = project.assets.get_node_graph_mut(&entry_graph_id).unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let read = graph.add_node(
            ReadFileNode::global_path(missing_path.to_string_lossy().to_string()),
            None,
        );
        read_node_key = read.node_key;

        graph
            .add_connection(&start.output_port_keys[0], &read.input_port_keys[0])
            .unwrap();
    }

    let compile_result = compile(&mut project, &CompileSettings::new_with_meta()).unwrap();
    let meta = compile_result.meta.unwrap();
    let mut executor = Executor::new(compile_result.program, ExecutorSettings::new());

    let (_, error) = run_until_done(&mut executor);
    let error = error.expect("reading missing file should return a runtime error");
    assert!(!executor.is_running());
    assert!(matches!(error.kind, RuntimeErrorKind::FileIo(_)));

    let traced_node_key = meta
        .trace
        .get(&error.graph_id)
        .and_then(|graph_trace| graph_trace.get(&error.instruction_address))
        .copied();
    assert_eq!(traced_node_key, Some(read_node_key));
}

#[test]
fn read_missing_json_asset_at_runtime_returns_missing_asset_error() {
    let mut project = Project::new();
    let asset_id = project
        .assets
        .create_asset(
            Some(ASSET_FOLDER_ASSET_ID),
            AssetKind::Json,
            "missing_later",
        )
        .unwrap();
    project
        .assets
        .loaded_assets
        .loaded_json
        .insert(asset_id, "{}".to_string());

    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let read = graph.add_node(ReadFileNode::asset(Some(asset_id)), None);
        graph
            .add_connection(&start.output_port_keys[0], &read.input_port_keys[0])
            .unwrap();
    }

    let mut program = compile(&mut project, &CompileSettings::new())
        .unwrap()
        .program;
    program.loaded_assets.loaded_json.remove(&asset_id);

    let mut executor = Executor::new(program, ExecutorSettings::new());
    let (_, error) = run_until_done(&mut executor);
    let error = error.expect("missing JSON asset should fail at runtime");
    assert!(!executor.is_running());
    assert!(matches!(error.kind, RuntimeErrorKind::MissingAsset(_)));
}

#[test]
fn subgraph_runtime_error_traces_to_subgraph_and_failing_node() {
    let mut project = Project::new();
    let subgraph_id = project
        .assets
        .create_asset(None, AssetKind::NodeGraph, "failing_subgraph")
        .unwrap();
    let failing_node_key;

    let subgraph_node = {
        let subgraph = project.assets.get_node_graph_mut(&subgraph_id).unwrap();
        let start = subgraph.get_node_handle(subgraph.start_node_key);
        let formula = subgraph.add_node(FormulaNode::from_expression("sqrt(-4)"), None);
        let print = subgraph.add_node(PrintNode, None);
        failing_node_key = formula.node_key;

        subgraph
            .add_connection(&start.output_port_keys[0], &print.input_port_keys[0])
            .unwrap();
        subgraph
            .add_connection(&formula.output_port_keys[0], &print.input_port_keys[1])
            .unwrap();

        SubGraphNode::from(subgraph_id, subgraph)
    };

    {
        let entry_graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = entry_graph.get_node_handle(entry_graph.start_node_key);
        let call = entry_graph.add_node(subgraph_node, None);
        entry_graph
            .add_connection(&start.output_port_keys[0], &call.input_port_keys[0])
            .unwrap();
    }

    let compile_result = compile(&mut project, &CompileSettings::new_with_meta()).unwrap();
    let meta = compile_result.meta.unwrap();
    let mut executor = Executor::new(compile_result.program, ExecutorSettings::new());

    let (_, error) = run_until_done(&mut executor);
    let error = error.expect("subgraph sqrt(-4) should fail at runtime");
    assert!(!executor.is_running());
    assert_eq!(error.graph_id, subgraph_id);
    assert!(matches!(error.kind, RuntimeErrorKind::Math(_)));

    let traced_node_key = meta
        .trace
        .get(&error.graph_id)
        .and_then(|graph_trace| graph_trace.get(&error.instruction_address))
        .copied();
    assert_eq!(traced_node_key, Some(failing_node_key));
}

#[test]
fn wait_rejects_nan_infinity_and_overflowing_durations() {
    for invalid_seconds in [f32::NAN, f32::INFINITY, f32::MAX] {
        let mut project = Project::new();
        {
            let graph = project
                .assets
                .get_node_graph_mut(&project.entry_graph)
                .unwrap();
            let start = graph.get_node_handle(graph.start_node_key);
            let wait = graph.add_node(WaitNode, None);
            graph
                .set_port_value(wait.input_port_keys[1], Value::Float(invalid_seconds))
                .unwrap();
            graph
                .add_connection(&start.output_port_keys[0], &wait.input_port_keys[0])
                .unwrap();
        }

        let program = compile(&mut project, &CompileSettings::new())
            .unwrap()
            .program;
        let mut executor = Executor::new(program, ExecutorSettings::new());
        let (_, error) = run_until_done(&mut executor);
        assert!(
            matches!(
                error.expect("invalid wait duration should fail").kind,
                RuntimeErrorKind::InvalidInput(_)
            ),
            "expected InvalidInput for wait duration {}",
            invalid_seconds
        );
        assert!(!executor.is_running());
    }
}

#[test]
fn show_math_graph_rejects_non_point2d_list_elements() {
    let mut compiled_graphs = std::collections::HashMap::new();
    compiled_graphs.insert(
        0,
        CompiledGraph::from(
            1,
            vec![
                Instruction::SetConst(0, Value::List(vec![Value::Integer(0)])),
                Instruction::ShowMathGraph(0),
                Instruction::Return,
            ],
        ),
    );
    let program = Program {
        entry_graph_id: 0,
        compiled_graphs,
        loaded_assets: LoadedAssets::new(),
    };

    let mut executor = Executor::new(program, ExecutorSettings::new());
    let (_, error) = run_until_done(&mut executor);
    let error = error.expect("non-point2d list should fail in ShowMathGraph");
    assert!(!executor.is_running());
    assert!(matches!(error.kind, RuntimeErrorKind::InvalidInput(_)));
}

#[test]
fn show_image_without_gui_returns_internal_runtime_error() {
    let mut project = Project::new();
    project
        .assets
        .loaded_assets
        .loaded_images
        .insert(0, egui::ColorImage::filled([1, 1], egui::Color32::WHITE));
    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let image = graph.add_node(ImageNode::from(0), None);
        let visualize = graph.add_node(VisualizeNode, None);
        graph
            .add_connection(&start.output_port_keys[0], &visualize.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&image.output_port_keys[0], &visualize.input_port_keys[1])
            .unwrap();
    }

    let program = compile(&mut project, &CompileSettings::new())
        .unwrap()
        .program;
    let mut executor = Executor::new(program, ExecutorSettings::new());
    let (_, error) = run_until_done(&mut executor);
    let error = error.expect("ShowImage without GUI should fail cleanly");
    assert!(!executor.is_running());
    assert!(matches!(error.kind, RuntimeErrorKind::Internal(_)));
}

#[test]
fn integer_addition_overflow_returns_math_runtime_error() {
    let mut compiled_graphs = std::collections::HashMap::new();
    compiled_graphs.insert(
        0,
        CompiledGraph::from(
            3,
            vec![
                Instruction::SetConst(0, Value::Integer(i32::MAX)),
                Instruction::SetConst(1, Value::Integer(1)),
                Instruction::Add(0, 1, 2),
                Instruction::Return,
            ],
        ),
    );
    let program = Program {
        entry_graph_id: 0,
        compiled_graphs,
        loaded_assets: LoadedAssets::new(),
    };

    let mut executor = Executor::new(program, ExecutorSettings::new());
    let (_, error) = run_until_done(&mut executor);
    let error = error.expect("i32::MAX + 1 should return a math overflow error");
    assert!(!executor.is_running());
    assert_eq!(error.instruction_address, 2);
    assert!(matches!(error.kind, RuntimeErrorKind::Math(_)));
}
