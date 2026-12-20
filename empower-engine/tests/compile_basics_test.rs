use empower_engine::{
    self,
    assets::{ASSET_FOLDER_ASSET_ID, AssetKind},
    compiler::{CompileSettings, Instruction, compile},
    node_graph::node::node_kind::{
        BranchNode, FormulaNode, ImageNode, ListNode, LoopNode, PrintNode, ReadFileNode,
        SubGraphNode, VisualizeNode,
    },
    value::Value,
};

#[test]
fn test_print_compile() {
    let mut project = empower_engine::project::Project::new();

    {
        let entry_node_graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();

        let start_node_handle = entry_node_graph.get_node_handle(entry_node_graph.start_node_key);
        let print_node_handle = entry_node_graph.add_node(PrintNode, None);

        let _ = entry_node_graph.add_connection(
            &start_node_handle.output_port_keys[0],
            &print_node_handle.input_port_keys[0],
        );
    }

    let compile_result = compile(&mut project, &CompileSettings::new()).unwrap();
    let program = compile_result.program;

    let compiled_graph = program.compiled_graphs.get(&project.entry_graph).unwrap();

    assert_eq!(
        compiled_graph.instructions[0],
        Instruction::SetConst(0, Value::Integer(0))
    );
    assert_eq!(compiled_graph.instructions[1], Instruction::Print(0));
    assert_eq!(compiled_graph.instructions[2], Instruction::End);
}

#[test]
fn test_branch_compile() {
    let mut project = empower_engine::project::Project::new();

    {
        let entry_node_graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();

        let start_node_handle = entry_node_graph.get_node_handle(entry_node_graph.start_node_key);
        let branch_node_handle = entry_node_graph.add_node(BranchNode, None);

        let _ = entry_node_graph.add_connection(
            &start_node_handle.output_port_keys[0],
            &branch_node_handle.input_port_keys[0],
        );
    }

    let compile_result = compile(&mut project, &CompileSettings::new()).unwrap();
    let program = compile_result.program;

    let compiled_graph = program.compiled_graphs.get(&project.entry_graph).unwrap();

    assert_eq!(
        compiled_graph.instructions[0],
        Instruction::SetConst(0, Value::Bool(false))
    );
    assert_eq!(
        compiled_graph.instructions[1],
        Instruction::JumpIfFalse(3, 0)
    );
    assert_eq!(compiled_graph.instructions[2], Instruction::Jump(3));
    assert_eq!(compiled_graph.instructions[3], Instruction::End);
}

#[test]
fn test_nested_branch_compile() {
    let mut project = empower_engine::project::Project::new();

    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let outer = graph.add_node(BranchNode, None);
        let inner = graph.add_node(BranchNode, None);

        graph
            .add_connection(&start.output_port_keys[0], &outer.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&outer.output_port_keys[0], &inner.input_port_keys[0])
            .unwrap();
    }

    let result = compile(&mut project, &CompileSettings::new()).unwrap();
    let instructions = &result.program.compiled_graphs[&project.entry_graph].instructions;

    assert_eq!(instructions[1], Instruction::JumpIfFalse(6, 0));
    assert_eq!(instructions[3], Instruction::JumpIfFalse(5, 1));
    assert_eq!(instructions[4], Instruction::Jump(5));
    assert_eq!(instructions[5], Instruction::Jump(6));
}

#[test]
fn test_loop_forever_compile() {
    let mut project = empower_engine::project::Project::new();

    {
        let entry_node_graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();

        let start_node_handle = entry_node_graph.get_node_handle(entry_node_graph.start_node_key);
        let loop_node_handle = entry_node_graph.add_node(LoopNode::forever(), None);

        let _ = entry_node_graph.add_connection(
            &start_node_handle.output_port_keys[0],
            &loop_node_handle.input_port_keys[0],
        );
    }

    let compile_result = compile(&mut project, &CompileSettings::new()).unwrap();
    let program = compile_result.program;

    let compiled_graph = program.compiled_graphs.get(&project.entry_graph).unwrap();

    assert_eq!(compiled_graph.instructions[0], Instruction::Jump(0));
    assert_eq!(compiled_graph.instructions[1], Instruction::End);
}

#[test]
fn test_loop_ranged_compile() {
    let mut project = empower_engine::project::Project::new();

    {
        let entry_node_graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();

        let start_node_handle = entry_node_graph.get_node_handle(entry_node_graph.start_node_key);
        let loop_node_handle = entry_node_graph.add_node(LoopNode::ranged(), None);

        let _ = entry_node_graph.add_connection(
            &start_node_handle.output_port_keys[0],
            &loop_node_handle.input_port_keys[0],
        );
    }

    let compile_result = compile(&mut project, &CompileSettings::new()).unwrap();
    let program = compile_result.program;

    let compiled_graph = program.compiled_graphs.get(&project.entry_graph).unwrap();

    assert_eq!(
        compiled_graph.instructions[0],
        Instruction::SetConst(0, Value::Integer(0))
    );
    assert_eq!(
        compiled_graph.instructions[1],
        Instruction::SetConst(1, Value::Integer(1))
    );
    assert_eq!(
        compiled_graph.instructions[2],
        Instruction::SetConst(2, Value::Integer(10))
    );
    assert_eq!(compiled_graph.instructions[3], Instruction::Copy(0, 4));
    assert_eq!(
        compiled_graph.instructions[4],
        Instruction::Compare(2, 4, 3)
    );
    assert_eq!(
        compiled_graph.instructions[5],
        Instruction::JumpIfTrue(8, 3)
    );
    assert_eq!(compiled_graph.instructions[6], Instruction::Add(4, 1, 4));
    assert_eq!(compiled_graph.instructions[7], Instruction::Jump(4));
    assert_eq!(compiled_graph.instructions[8], Instruction::End);
}

#[test]
fn test_subgraph_compile() {
    let mut project = empower_engine::project::Project::new();

    let function_asset_creation_result =
        project
            .assets
            .create_asset(None, AssetKind::NodeGraph, "function");
    let function_graph_id = function_asset_creation_result.unwrap();

    {
        let subgraph_node = {
            let function_graph = project
                .assets
                .get_node_graph_mut(&function_graph_id)
                .unwrap();
            let print_node_handle = function_graph.add_node(PrintNode, None);

            let start_node_handle = function_graph.get_node_handle(function_graph.start_node_key);
            let end_node_handle =
                function_graph.get_node_handle(function_graph.end_node_key.unwrap());
            let _ = function_graph.add_connection(
                &start_node_handle.output_port_keys[0],
                &print_node_handle.input_port_keys[0],
            );
            let _ = function_graph.add_connection(
                &print_node_handle.output_port_keys[0],
                &end_node_handle.input_port_keys[0],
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

    let compiled_entry_graph = program.compiled_graphs.get(&project.entry_graph).unwrap();
    let compiled_function_graph = program.compiled_graphs.get(&function_graph_id).unwrap();

    assert_eq!(
        compiled_entry_graph.instructions[0],
        Instruction::CallGraph {
            graph_id: function_graph_id,
            input_registers: Vec::new(),
            output_registers: Vec::new(),
        }
    );
    assert_eq!(compiled_entry_graph.instructions[1], Instruction::End);

    assert_eq!(
        compiled_function_graph.instructions[0],
        Instruction::SetConst(0, Value::Integer(0))
    );
    assert_eq!(
        compiled_function_graph.instructions[1],
        Instruction::Print(0)
    );
    assert_eq!(compiled_function_graph.instructions.len(), 3);
    assert_eq!(compiled_function_graph.instructions[2], Instruction::End);
}

#[test]
fn test_visualize_unconnected_fails_compile() {
    let mut project = empower_engine::project::Project::new();

    {
        let entry_node_graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();

        let start_node_handle = entry_node_graph.get_node_handle(entry_node_graph.start_node_key);
        let visualize_handle = entry_node_graph.add_node(VisualizeNode, None);

        entry_node_graph
            .add_connection(
                &start_node_handle.output_port_keys[0],
                &visualize_handle.input_port_keys[0],
            )
            .unwrap();
    }

    let error = compile(&mut project, &CompileSettings::new())
        .err()
        .expect("unconnected visualize node should fail compilation");
    assert!(error.contains("connected input"));
}

#[test]
fn test_image_feeds_visualize_compile() {
    let mut project = empower_engine::project::Project::new();
    let image_asset_id = 42;

    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let image = graph.add_node(ImageNode::from(image_asset_id), None);
        let visualize = graph.add_node(VisualizeNode, None);

        graph
            .add_connection(&start.output_port_keys[0], &visualize.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&image.output_port_keys[0], &visualize.input_port_keys[1])
            .unwrap();
    }

    let result = compile(&mut project, &CompileSettings::new()).unwrap();
    let instructions = &result.program.compiled_graphs[&project.entry_graph].instructions;

    assert_eq!(
        instructions[0],
        Instruction::SetConst(0, Value::Image(Some(image_asset_id)))
    );
    assert_eq!(instructions[1], Instruction::ShowImage(0));
    assert_eq!(instructions[2], Instruction::End);
}

#[test]
fn test_math_function_feeds_visualize_compile() {
    let mut project = empower_engine::project::Project::new();

    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let formula = graph.add_node(FormulaNode::from_expression("f(x) = sin(x)"), None);
        let visualize = graph.add_node(VisualizeNode, None);

        graph
            .add_connection(&start.output_port_keys[0], &visualize.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&formula.output_port_keys[0], &visualize.input_port_keys[1])
            .unwrap();
    }

    let result = compile(&mut project, &CompileSettings::new()).unwrap();
    let instructions = &result.program.compiled_graphs[&project.entry_graph].instructions;

    assert!(matches!(
        instructions[0],
        Instruction::CreateMathFunction { output: 0, .. }
    ));
    assert_eq!(instructions[1], Instruction::ShowMathGraph(0));
    assert_eq!(instructions[2], Instruction::End);
}

#[test]
fn test_list_feeds_visualize_compile() {
    let mut project = empower_engine::project::Project::new();

    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let mut point_list = ListNode::new();
        point_list.value_type = "point2d".to_string();
        let list = graph.add_node(point_list, None);
        let visualize = graph.add_node(VisualizeNode, None);

        graph
            .add_connection(&start.output_port_keys[0], &visualize.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&list.output_port_keys[0], &visualize.input_port_keys[1])
            .unwrap();
    }

    let result = compile(&mut project, &CompileSettings::new()).unwrap();
    let instructions = &result.program.compiled_graphs[&project.entry_graph].instructions;

    assert_eq!(
        instructions[0],
        Instruction::SetConst(0, Value::Point2d(0.0, 0.0))
    );
    assert_eq!(
        instructions[1],
        Instruction::SetConst(1, Value::Point2d(0.0, 0.0))
    );
    assert_eq!(instructions[2], Instruction::CreateList(vec![0, 1], 2));
    assert_eq!(instructions[3], Instruction::ShowMathGraph(2));
    assert_eq!(instructions[4], Instruction::End);
}

#[test]
fn test_unconnected_port_without_value_fails_compile_cleanly() {
    let mut project = empower_engine::project::Project::new();

    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let print = graph.add_node(PrintNode, None);

        graph
            .add_connection(&start.output_port_keys[0], &print.input_port_keys[0])
            .unwrap();
        graph
            .ports
            .get_mut(&print.input_port_keys[1])
            .unwrap()
            .value = None;
    }

    let error = compile(&mut project, &CompileSettings::new())
        .err()
        .expect("unconnected port with None value should fail compilation cleanly");
    assert!(error.contains("no valid value"));
}

#[test]
fn test_incompatible_forced_connection_fails_compile() {
    let mut project = empower_engine::project::Project::new();

    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let list = graph.add_node(ListNode::new(), None);
        let visualize = graph.add_node(VisualizeNode, None);

        graph
            .add_connection(&start.output_port_keys[0], &visualize.input_port_keys[0])
            .unwrap();
        // Force a stale incompatible connection directly (e.g. from a hand-edited graph).
        graph
            .connections_in
            .insert(visualize.input_port_keys[1], list.output_port_keys[0]);
    }

    let error = compile(&mut project, &CompileSettings::new())
        .err()
        .expect("incompatible connection should fail compilation");
    assert!(error.contains("Incompatible connection"));
}

#[test]
fn test_read_file_as_asset_compile() {
    let mut project = empower_engine::project::Project::new();

    let asset_id =
        project
            .assets
            .create_asset(Some(ASSET_FOLDER_ASSET_ID), AssetKind::Json, "test");

    let Ok(asset_id) = asset_id else {
        panic!("unable to create json asset");
    };

    {
        let entry_node_graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();

        let start_node_handle = entry_node_graph.get_node_handle(entry_node_graph.start_node_key);
        let read_file_handle = entry_node_graph.add_node(ReadFileNode::asset(Some(asset_id)), None);

        let _ = entry_node_graph.add_connection(
            &start_node_handle.output_port_keys[0],
            &read_file_handle.input_port_keys[0],
        );
    }

    let compile_result = compile(&mut project, &CompileSettings::new()).unwrap();
    let program = compile_result.program;

    let compiled_graph = program.compiled_graphs.get(&project.entry_graph).unwrap();

    assert_eq!(
        compiled_graph.instructions[0],
        Instruction::ReadAsset(0, asset_id)
    );
    assert_eq!(compiled_graph.instructions[1], Instruction::End);
}
