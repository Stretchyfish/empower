use empower_engine::{
    assets::AssetKind,
    compiler::{CompileSettings, compile},
    executor::{Executor, ExecutorSettings, RuntimeErrorKind},
    node_graph::{
        NodeGraph,
        node::node_kind::{
            BranchNode, FormulaNode, InputsNode, LoopNode, OutputsNode, PrintNode, SubGraphNode,
        },
    },
    project::Project,
    value::{BaseType, Value, ValueType},
};

fn run_project(project: &mut Project) -> (Vec<String>, Option<RuntimeErrorKind>) {
    let compile_result = compile(project, &CompileSettings::new()).expect("compilation succeeded");
    let mut executor = Executor::new(compile_result.program, ExecutorSettings::new());
    let mut outputs = Vec::new();
    while executor.is_running() {
        let step_output = executor.run(None);
        outputs.extend(step_output.outputs);
        if let Some(error) = step_output.error {
            return (outputs, Some(error.kind));
        }
    }
    (outputs, None)
}

#[test]
fn sub_graph_defaults_to_protected_inputs_and_outputs_nodes() {
    let mut project = Project::new();
    assert!(
        project
            .assets
            .get_node_graph(&project.entry_graph)
            .unwrap()
            .is_entry_graph()
    );

    let sub_graph_id = project
        .assets
        .create_asset(None, AssetKind::NodeGraph, "worker")
        .unwrap();

    let sub_graph = project.assets.get_node_graph_mut(&sub_graph_id).unwrap();
    assert!(!sub_graph.is_entry_graph());
    assert!(sub_graph.end_node_key.is_some());

    let start_key = sub_graph.start_node_key;
    let end_key = sub_graph.end_node_key.unwrap();
    assert!(sub_graph.nodes[&start_key].kind.as_any().is::<InputsNode>());
    assert!(sub_graph.nodes[&end_key].kind.as_any().is::<OutputsNode>());

    assert!(!sub_graph.remove_node(&start_key));
    assert!(!sub_graph.remove_node(&end_key));
    assert!(sub_graph.nodes.contains_key(&start_key));
    assert!(sub_graph.nodes.contains_key(&end_key));
}

#[test]
fn sub_graph_passes_inputs_and_returns_outputs_downstream() {
    let mut project = Project::new();
    let sub_graph_id = project
        .assets
        .create_asset(None, AssetKind::NodeGraph, "scale_offset")
        .unwrap();

    let sub_graph_node = {
        let sub_graph = project.assets.get_node_graph_mut(&sub_graph_id).unwrap();
        let inputs_key = sub_graph.start_node_key;
        let outputs_key = sub_graph.end_node_key.unwrap();

        let inputs_kind = sub_graph
            .nodes
            .get_mut(&inputs_key)
            .unwrap()
            .kind
            .as_any_mut()
            .downcast_mut::<InputsNode>()
            .unwrap();
        inputs_kind.add_data_port("x", ValueType::single(BaseType::Float));
        inputs_kind.add_data_port("gain", ValueType::single(BaseType::Float));
        sub_graph.refresh_node(&inputs_key);

        let outputs_kind = sub_graph
            .nodes
            .get_mut(&outputs_key)
            .unwrap()
            .kind
            .as_any_mut()
            .downcast_mut::<OutputsNode>()
            .unwrap();
        outputs_kind.add_data_port("result", ValueType::single(BaseType::Float));
        sub_graph.refresh_node(&outputs_key);

        let inputs_handle = sub_graph.get_node_handle(inputs_key);
        let outputs_handle = sub_graph.get_node_handle(outputs_key);
        let formula = sub_graph.add_node(FormulaNode::from_expression("x * gain + 1"), None);

        // No execution wire to OutputsNode needed: OutputsNode triggers automatically on completion.
        sub_graph
            .add_connection(
                &inputs_handle.output_port_keys[1],
                &formula.input_port_keys[0],
            )
            .unwrap();
        sub_graph
            .add_connection(
                &inputs_handle.output_port_keys[2],
                &formula.input_port_keys[1],
            )
            .unwrap();
        sub_graph
            .add_connection(
                &formula.output_port_keys[0],
                &outputs_handle.input_port_keys[0],
            )
            .unwrap();

        SubGraphNode::from(sub_graph_id, sub_graph)
    };

    {
        let entry = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = entry.get_node_handle(entry.start_node_key);
        let sub_handle = entry.add_node(sub_graph_node, None);
        let print = entry.add_node(PrintNode, None);

        entry
            .set_port_value(sub_handle.input_port_keys[1], Value::Float(4.0))
            .unwrap();
        entry
            .set_port_value(sub_handle.input_port_keys[2], Value::Float(2.5))
            .unwrap();

        entry
            .add_connection(&start.output_port_keys[0], &sub_handle.input_port_keys[0])
            .unwrap();
        entry
            .add_connection(&sub_handle.output_port_keys[0], &print.input_port_keys[0])
            .unwrap();
        entry
            .add_connection(&sub_handle.output_port_keys[1], &print.input_port_keys[1])
            .unwrap();
    }

    let (outputs, error) = run_project(&mut project);
    assert!(error.is_none());
    assert_eq!(outputs, vec!["11.0"]);
}

#[test]
fn sub_graph_executes_synchronously_inside_ranged_loop() {
    let mut project = Project::new();
    let double_graph_id = project
        .assets
        .create_asset(None, AssetKind::NodeGraph, "double")
        .unwrap();

    let sub_graph_node = {
        let sub_graph = project.assets.get_node_graph_mut(&double_graph_id).unwrap();
        let inputs_key = sub_graph.start_node_key;
        let outputs_key = sub_graph.end_node_key.unwrap();

        sub_graph
            .nodes
            .get_mut(&inputs_key)
            .unwrap()
            .kind
            .as_any_mut()
            .downcast_mut::<InputsNode>()
            .unwrap()
            .add_data_port("n", ValueType::single(BaseType::Integer));
        sub_graph.refresh_node(&inputs_key);

        sub_graph
            .nodes
            .get_mut(&outputs_key)
            .unwrap()
            .kind
            .as_any_mut()
            .downcast_mut::<OutputsNode>()
            .unwrap()
            .add_data_port("doubled", ValueType::single(BaseType::Float));
        sub_graph.refresh_node(&outputs_key);

        let inputs = sub_graph.get_node_handle(inputs_key);
        let outputs = sub_graph.get_node_handle(outputs_key);
        let formula = sub_graph.add_node(FormulaNode::from_expression("n * 2"), None);

        sub_graph
            .add_connection(&inputs.output_port_keys[1], &formula.input_port_keys[0])
            .unwrap();
        sub_graph
            .add_connection(&formula.output_port_keys[0], &outputs.input_port_keys[0])
            .unwrap();

        SubGraphNode::from(double_graph_id, sub_graph)
    };

    {
        let entry = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = entry.get_node_handle(entry.start_node_key);
        let loop_node = entry.add_node(LoopNode::ranged(), None);
        let sub = entry.add_node(sub_graph_node, None);
        let print = entry.add_node(PrintNode, None);

        entry
            .set_port_value(loop_node.input_port_keys[1], Value::Integer(1))
            .unwrap();
        entry
            .set_port_value(loop_node.input_port_keys[2], Value::Integer(1))
            .unwrap();
        entry
            .set_port_value(loop_node.input_port_keys[3], Value::Integer(4))
            .unwrap();

        entry
            .add_connection(&start.output_port_keys[0], &loop_node.input_port_keys[0])
            .unwrap();
        entry
            .add_connection(&loop_node.output_port_keys[0], &sub.input_port_keys[0])
            .unwrap();
        entry
            .add_connection(&loop_node.output_port_keys[2], &sub.input_port_keys[1])
            .unwrap();
        entry
            .add_connection(&sub.output_port_keys[0], &print.input_port_keys[0])
            .unwrap();
        entry
            .add_connection(&sub.output_port_keys[1], &print.input_port_keys[1])
            .unwrap();
    }

    let (outputs, error) = run_project(&mut project);
    assert!(error.is_none());
    assert_eq!(outputs, vec!["2.0", "4.0", "6.0"]);
}

#[test]
fn forked_consumer_samples_execution_producer_without_recompiling_it() {
    let mut project = Project::new();
    let echo_id = project
        .assets
        .create_asset(None, AssetKind::NodeGraph, "echo")
        .unwrap();

    let sub_graph_node = {
        let sub = project.assets.get_node_graph_mut(&echo_id).unwrap();
        let inputs_key = sub.start_node_key;
        let outputs_key = sub.end_node_key.unwrap();

        sub.nodes
            .get_mut(&inputs_key)
            .unwrap()
            .kind
            .as_any_mut()
            .downcast_mut::<InputsNode>()
            .unwrap()
            .add_data_port("value", ValueType::single(BaseType::Integer));
        sub.refresh_node(&inputs_key);

        sub.nodes
            .get_mut(&outputs_key)
            .unwrap()
            .kind
            .as_any_mut()
            .downcast_mut::<OutputsNode>()
            .unwrap()
            .add_data_port("out", ValueType::single(BaseType::Integer));
        sub.refresh_node(&outputs_key);

        let inputs = sub.get_node_handle(inputs_key);
        let outputs = sub.get_node_handle(outputs_key);
        sub.add_connection(&inputs.output_port_keys[1], &outputs.input_port_keys[0])
            .unwrap();

        SubGraphNode::from(echo_id, sub)
    };

    {
        let entry = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = entry.get_node_handle(entry.start_node_key);
        let producer_loop = entry.add_node(LoopNode::ranged(), None);
        let consumer_sub = entry.add_node(sub_graph_node, None);
        let print = entry.add_node(PrintNode, None);

        entry
            .set_port_value(producer_loop.input_port_keys[1], Value::Integer(5))
            .unwrap();
        entry
            .set_port_value(producer_loop.input_port_keys[2], Value::Integer(1))
            .unwrap();
        entry
            .set_port_value(producer_loop.input_port_keys[3], Value::Integer(6))
            .unwrap();

        // Fork from StartNode to both producer_loop and consumer_sub.
        entry
            .add_connection(
                &start.output_port_keys[0],
                &producer_loop.input_port_keys[0],
            )
            .unwrap();
        entry
            .add_connection(&start.output_port_keys[0], &consumer_sub.input_port_keys[0])
            .unwrap();
        // Consumer samples producer_loop's data output port across branches.
        entry
            .add_connection(
                &producer_loop.output_port_keys[2],
                &consumer_sub.input_port_keys[1],
            )
            .unwrap();
        entry
            .add_connection(&consumer_sub.output_port_keys[0], &print.input_port_keys[0])
            .unwrap();
        entry
            .add_connection(&consumer_sub.output_port_keys[1], &print.input_port_keys[1])
            .unwrap();
    }

    let (outputs, error) = run_project(&mut project);
    assert!(error.is_none());
    assert_eq!(outputs.len(), 1);
    assert!(outputs[0] == "0" || outputs[0] == "5");
}

#[test]
fn recursive_sub_graph_halts_with_call_depth_error() {
    let mut project = Project::new();
    let recursive_id = project
        .assets
        .create_asset(None, AssetKind::NodeGraph, "recurse")
        .unwrap();

    let self_call = {
        let sub = project.assets.get_node_graph(&recursive_id).unwrap();
        SubGraphNode::from(recursive_id, sub)
    };

    {
        let sub = project.assets.get_node_graph_mut(&recursive_id).unwrap();
        let inputs = sub.get_node_handle(sub.start_node_key);
        let call = sub.add_node(self_call.clone(), None);
        sub.add_connection(&inputs.output_port_keys[0], &call.input_port_keys[0])
            .unwrap();
    }

    {
        let entry = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = entry.get_node_handle(entry.start_node_key);
        let call = entry.add_node(self_call, None);
        entry
            .add_connection(&start.output_port_keys[0], &call.input_port_keys[0])
            .unwrap();
    }

    let (_, error) = run_project(&mut project);
    assert!(matches!(error, Some(RuntimeErrorKind::Internal(_))));
}

#[test]
fn sub_graph_branch_with_shared_pure_data_node_returns_safely_on_both_paths() {
    for allow_branch in [true, false] {
        let mut project = Project::new();
        let branched_id = project
            .assets
            .create_asset(None, AssetKind::NodeGraph, "branched_formula")
            .unwrap();

        let sub_node = {
            let sub = project.assets.get_node_graph_mut(&branched_id).unwrap();
            let inputs_key = sub.start_node_key;
            let outputs_key = sub.end_node_key.unwrap();

            let inputs_kind = sub
                .nodes
                .get_mut(&inputs_key)
                .unwrap()
                .kind
                .as_any_mut()
                .downcast_mut::<InputsNode>()
                .unwrap();
            inputs_kind.add_data_port("allow", ValueType::single(BaseType::Bool));
            inputs_kind.add_data_port("x", ValueType::single(BaseType::Float));
            sub.refresh_node(&inputs_key);

            sub.nodes
                .get_mut(&outputs_key)
                .unwrap()
                .kind
                .as_any_mut()
                .downcast_mut::<OutputsNode>()
                .unwrap()
                .add_data_port("doubled", ValueType::single(BaseType::Float));
            sub.refresh_node(&outputs_key);

            let inputs = sub.get_node_handle(inputs_key);
            let outputs = sub.get_node_handle(outputs_key);
            let branch = sub.add_node(BranchNode, None);
            let formula = sub.add_node(FormulaNode::from_expression("x * 2"), None);
            let branch_print = sub.add_node(PrintNode, None);

            sub.add_connection(&inputs.output_port_keys[0], &branch.input_port_keys[0])
                .unwrap();
            sub.add_connection(&inputs.output_port_keys[1], &branch.input_port_keys[1])
                .unwrap();
            sub.add_connection(&inputs.output_port_keys[2], &formula.input_port_keys[0])
                .unwrap();
            // True branch pulls `formula` into `branch_print`, while false branch does nothing.
            sub.add_connection(
                &branch.output_port_keys[0],
                &branch_print.input_port_keys[0],
            )
            .unwrap();
            sub.add_connection(
                &formula.output_port_keys[0],
                &branch_print.input_port_keys[1],
            )
            .unwrap();
            // OutputsNode also reads `formula`; must still evaluate cleanly when false branch runs!
            sub.add_connection(&formula.output_port_keys[0], &outputs.input_port_keys[0])
                .unwrap();

            SubGraphNode::from(branched_id, sub)
        };

        {
            let entry = project
                .assets
                .get_node_graph_mut(&project.entry_graph)
                .unwrap();
            let start = entry.get_node_handle(entry.start_node_key);
            let call = entry.add_node(sub_node, None);
            let print = entry.add_node(PrintNode, None);

            entry
                .set_port_value(call.input_port_keys[1], Value::Bool(allow_branch))
                .unwrap();
            entry
                .set_port_value(call.input_port_keys[2], Value::Float(7.0))
                .unwrap();
            entry
                .add_connection(&start.output_port_keys[0], &call.input_port_keys[0])
                .unwrap();
            entry
                .add_connection(&call.output_port_keys[0], &print.input_port_keys[0])
                .unwrap();
            entry
                .add_connection(&call.output_port_keys[1], &print.input_port_keys[1])
                .unwrap();
        }

        let (outputs, error) = run_project(&mut project);
        assert!(error.is_none(), "failed when allow_branch={allow_branch}");
        if allow_branch {
            assert_eq!(outputs, vec!["14.0", "14.0"]);
        } else {
            assert_eq!(outputs, vec!["14.0"]);
        }
    }
}

#[test]
fn sync_subgraph_nodes_updates_ports_and_preserves_valid_connections() {
    let mut project = Project::new();
    let sub_id = project
        .assets
        .create_asset(None, AssetKind::NodeGraph, "sync_target")
        .unwrap();

    let sub_node = {
        let sub = project.assets.get_node_graph_mut(&sub_id).unwrap();
        let inputs_key = sub.start_node_key;
        sub.nodes
            .get_mut(&inputs_key)
            .unwrap()
            .kind
            .as_any_mut()
            .downcast_mut::<InputsNode>()
            .unwrap()
            .add_data_port("a", ValueType::single(BaseType::Integer));
        sub.refresh_node(&inputs_key);
        SubGraphNode::from(sub_id, sub)
    };

    let sub_node_key = {
        let entry = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = entry.get_node_handle(entry.start_node_key);
        let handle = entry.add_node(sub_node, None);
        entry
            .add_connection(&start.output_port_keys[0], &handle.input_port_keys[0])
            .unwrap();
        handle.node_key
    };

    {
        let sub = project.assets.get_node_graph_mut(&sub_id).unwrap();
        let inputs_key = sub.start_node_key;
        let outputs_key = sub.end_node_key.unwrap();
        sub.nodes
            .get_mut(&inputs_key)
            .unwrap()
            .kind
            .as_any_mut()
            .downcast_mut::<InputsNode>()
            .unwrap()
            .add_data_port("b", ValueType::single(BaseType::Float));
        sub.refresh_node(&inputs_key);
        sub.nodes
            .get_mut(&outputs_key)
            .unwrap()
            .kind
            .as_any_mut()
            .downcast_mut::<OutputsNode>()
            .unwrap()
            .add_data_port("out", ValueType::single(BaseType::Text));
        sub.refresh_node(&outputs_key);
    }

    project.sync_subgraph_nodes(sub_id);

    let entry = project.assets.get_node_graph(&project.entry_graph).unwrap();
    let synced_node = &entry.nodes[&sub_node_key];
    // Exec + a + b
    assert_eq!(synced_node.input_port_keys.len(), 3);
    // Exec + out
    assert_eq!(synced_node.output_port_keys.len(), 2);
    // Existing exec connection is preserved
    assert!(
        entry
            .connections_in
            .contains_key(&synced_node.input_port_keys[0])
    );
}

#[test]
fn compiling_sub_graph_as_entry_graph_returns_clear_error() {
    let mut project = Project::new();
    let sub_id = project
        .assets
        .create_asset(None, AssetKind::NodeGraph, "sub_only")
        .unwrap();
    project.entry_graph = sub_id;

    let result = compile(&mut project, &CompileSettings::new());
    assert!(result.is_err());
    assert!(result.err().unwrap().contains("start node"));
}

#[test]
fn node_graph_json_roundtrip_preserves_inputs_and_outputs_nodes() {
    let mut graph = NodeGraph::new_sub_graph("roundtrip");
    let inputs_key = graph.start_node_key;
    graph
        .nodes
        .get_mut(&inputs_key)
        .unwrap()
        .kind
        .as_any_mut()
        .downcast_mut::<InputsNode>()
        .unwrap()
        .add_data_port("label", ValueType::single(BaseType::Text));
    graph.refresh_node(&inputs_key);

    let json = graph.to_json();
    let restored = NodeGraph::from_json(&json).unwrap();
    assert!(!restored.is_entry_graph());
    assert_eq!(restored.end_node_key, graph.end_node_key);
    assert_eq!(
        restored
            .get_node_output_ports(restored.start_node_key)
            .len(),
        2
    );
}

#[test]
fn renaming_interface_ports_preserves_internal_and_external_connections() {
    let mut project = Project::new();
    let sub_id = project
        .assets
        .create_asset(None, AssetKind::NodeGraph, "rename_target")
        .unwrap();

    let (sub_node, internal_formula_in, internal_outputs_in) = {
        let sub = project.assets.get_node_graph_mut(&sub_id).unwrap();
        let inputs_key = sub.start_node_key;
        let outputs_key = sub.end_node_key.unwrap();

        sub.nodes
            .get_mut(&inputs_key)
            .unwrap()
            .kind
            .as_any_mut()
            .downcast_mut::<InputsNode>()
            .unwrap()
            .add_data_port("input_1", ValueType::single(BaseType::Float));
        sub.refresh_node(&inputs_key);

        sub.nodes
            .get_mut(&outputs_key)
            .unwrap()
            .kind
            .as_any_mut()
            .downcast_mut::<OutputsNode>()
            .unwrap()
            .add_data_port("output_1", ValueType::single(BaseType::Float));
        sub.refresh_node(&outputs_key);

        let inputs = sub.get_node_handle(inputs_key);
        let outputs = sub.get_node_handle(outputs_key);
        let formula = sub.add_node(FormulaNode::from_expression("x * 2"), None);

        sub.add_connection(&inputs.output_port_keys[1], &formula.input_port_keys[0])
            .unwrap();
        sub.add_connection(&formula.output_port_keys[0], &outputs.input_port_keys[0])
            .unwrap();

        (
            SubGraphNode::from(sub_id, sub),
            formula.input_port_keys[0],
            outputs.input_port_keys[0],
        )
    };

    let (sub_node_key, external_input_port, external_print_in) = {
        let entry = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = entry.get_node_handle(entry.start_node_key);
        let source = entry.add_node(FormulaNode::from_expression("5"), None);
        let call = entry.add_node(sub_node, None);
        let print = entry.add_node(PrintNode, None);

        entry
            .add_connection(&start.output_port_keys[0], &call.input_port_keys[0])
            .unwrap();
        entry
            .add_connection(&source.output_port_keys[0], &call.input_port_keys[1])
            .unwrap();
        entry
            .add_connection(&call.output_port_keys[0], &print.input_port_keys[0])
            .unwrap();
        entry
            .add_connection(&call.output_port_keys[1], &print.input_port_keys[1])
            .unwrap();

        (
            call.node_key,
            call.input_port_keys[1],
            print.input_port_keys[1],
        )
    };

    // Rename `input_1` -> `imu` and `output_1` -> `cmd` in place.
    {
        let sub = project.assets.get_node_graph_mut(&sub_id).unwrap();
        let inputs_key = sub.start_node_key;
        let outputs_key = sub.end_node_key.unwrap();

        sub.nodes
            .get_mut(&inputs_key)
            .unwrap()
            .kind
            .as_any_mut()
            .downcast_mut::<InputsNode>()
            .unwrap()
            .ports[0]
            .name = "imu".to_string();
        sub.refresh_node(&inputs_key);

        sub.nodes
            .get_mut(&outputs_key)
            .unwrap()
            .kind
            .as_any_mut()
            .downcast_mut::<OutputsNode>()
            .unwrap()
            .ports[0]
            .name = "cmd".to_string();
        sub.refresh_node(&outputs_key);
    }

    project.sync_subgraph_nodes(sub_id);

    // Internal connections and renamed port names are preserved.
    let sub = project.assets.get_node_graph(&sub_id).unwrap();
    let inputs_port_key = sub.nodes[&sub.start_node_key].output_port_keys[1];
    assert_eq!(sub.ports[&inputs_port_key].name, "imu");
    assert_eq!(
        sub.connections_in.get(&internal_formula_in),
        Some(&inputs_port_key)
    );
    assert_eq!(sub.ports[&internal_outputs_in].name, "cmd");
    assert!(sub.connections_in.contains_key(&internal_outputs_in));

    // External SubGraphNode connections and renamed port names are preserved.
    let entry = project.assets.get_node_graph(&project.entry_graph).unwrap();
    let synced_call = &entry.nodes[&sub_node_key];
    assert_eq!(synced_call.input_port_keys[1], external_input_port);
    assert_eq!(entry.ports[&external_input_port].name, "imu");
    assert!(entry.connections_in.contains_key(&external_input_port));
    assert_eq!(entry.ports[&synced_call.output_port_keys[1]].name, "cmd");
    assert_eq!(
        entry.connections_in.get(&external_print_in),
        Some(&synced_call.output_port_keys[1])
    );

    // And the renamed graph still compiles and executes cleanly.
    let (outputs, error) = run_project(&mut project);
    assert!(error.is_none());
    assert_eq!(outputs, vec!["10.0"]);
}
