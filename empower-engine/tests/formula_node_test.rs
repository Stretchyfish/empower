use empower_engine::{
    compiler::{CompileSettings, Program, compile},
    executor::{Executor, ExecutorSettings},
    node_graph::node::node_kind::{FormulaNode, ListNode, LoopNode, MathGraphNode, PrintNode},
    project::Project,
    value::Value,
};

fn run_project_outputs(project: &mut Project) -> Vec<String> {
    let program = compile(project, &CompileSettings::new())
        .expect("project should compile")
        .program;
    let mut executor = Executor::new(program, ExecutorSettings::new());
    let mut outputs = Vec::new();
    while executor.is_running() {
        outputs.extend(executor.run(None).outputs);
    }
    outputs
}

#[test]
fn formula_node_evaluates_mixed_float_and_int_inputs() {
    let mut project = Project::new();
    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let formula = graph.add_node(FormulaNode::from_expression("a * 2 + b"), None);
        let print = graph.add_node(PrintNode, None);

        graph
            .set_port_value(formula.input_port_keys[0], Value::Integer(3))
            .unwrap();
        graph
            .set_port_value(formula.input_port_keys[1], Value::Float(1.5))
            .unwrap();

        graph
            .add_connection(&start.output_port_keys[0], &print.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&formula.output_port_keys[0], &print.input_port_keys[1])
            .unwrap();
    }

    assert_eq!(run_project_outputs(&mut project), vec!["7.5"]);
}

#[test]
fn formula_node_with_multiple_wired_upstream_nodes() {
    let mut project = Project::new();
    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let left = graph.add_node(FormulaNode::from_expression("2 + 3"), None);
        let right = graph.add_node(FormulaNode::from_expression("4 * 5"), None);
        let combined = graph.add_node(FormulaNode::from_expression("x + y"), None);
        let print = graph.add_node(PrintNode, None);

        graph
            .add_connection(&left.output_port_keys[0], &combined.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&right.output_port_keys[0], &combined.input_port_keys[1])
            .unwrap();
        graph
            .add_connection(&start.output_port_keys[0], &print.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&combined.output_port_keys[0], &print.input_port_keys[1])
            .unwrap();
    }

    assert_eq!(run_project_outputs(&mut project), vec!["25.0"]);
}

#[test]
fn formula_node_evaluates_inside_ranged_loop() {
    let mut project = Project::new();
    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let loop_node = graph.add_node(LoopNode::ranged(), None);
        let formula = graph.add_node(FormulaNode::from_expression("x * 2 + 1"), None);
        let print = graph.add_node(PrintNode, None);

        graph
            .set_port_value(loop_node.input_port_keys[1], Value::Integer(0))
            .unwrap();
        graph
            .set_port_value(loop_node.input_port_keys[2], Value::Integer(1))
            .unwrap();
        graph
            .set_port_value(loop_node.input_port_keys[3], Value::Integer(3))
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

    assert_eq!(run_project_outputs(&mut project), vec!["1.0", "3.0", "5.0"]);
}

#[test]
fn formula_node_syntax_error_fails_compilation() {
    let mut project = Project::new();
    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let formula = graph.add_node(FormulaNode::from_expression("1 + * 2"), None);
        let print = graph.add_node(PrintNode, None);

        graph
            .add_connection(&start.output_port_keys[0], &print.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&formula.output_port_keys[0], &print.input_port_keys[1])
            .unwrap();
    }

    assert!(compile(&mut project, &CompileSettings::new()).is_err());
}

#[test]
fn cyclic_formula_data_dependency_fails_compilation() {
    let mut project = Project::new();
    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let first = graph.add_node(FormulaNode::from_expression("a + 1"), None);
        let second = graph.add_node(FormulaNode::from_expression("b + 1"), None);
        let print = graph.add_node(PrintNode, None);

        graph
            .add_connection(&first.output_port_keys[0], &second.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&second.output_port_keys[0], &first.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&start.output_port_keys[0], &print.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&first.output_port_keys[0], &print.input_port_keys[1])
            .unwrap();
    }

    assert!(compile(&mut project, &CompileSettings::new()).is_err());
}

#[test]
fn refreshing_formula_node_preserves_matching_variable_ports_and_handles_incomplete_edits() {
    let mut project = Project::new();
    let graph = project
        .assets
        .get_node_graph_mut(&project.entry_graph)
        .unwrap();

    let source = graph.add_node(FormulaNode::from_expression("10"), None);
    let formula = graph.add_node(FormulaNode::from_expression("a + b"), None);
    let port_a = formula.input_port_keys[0];
    let port_b = formula.input_port_keys[1];

    graph
        .add_connection(&source.output_port_keys[0], &port_b)
        .unwrap();
    graph.set_port_value(port_a, Value::Float(42.0)).unwrap();

    // Mid-keystroke invalid expression keeps existing ports and wires intact.
    {
        let node = graph.nodes.get_mut(&formula.node_key).unwrap();
        let formula_kind = node
            .kind
            .as_any_mut()
            .downcast_mut::<FormulaNode>()
            .unwrap();
        formula_kind.expression = "a + b * ".to_string();
    }
    graph.refresh_node(&formula.node_key);
    assert_eq!(
        graph.nodes.get(&formula.node_key).unwrap().input_port_keys,
        vec![port_a, port_b]
    );
    assert_eq!(
        graph.connections_in.get(&port_b),
        Some(&source.output_port_keys[0])
    );

    // Changing `a + b` -> `b + c` preserves `b`'s key and connection, removes `a`, and adds `c`.
    {
        let node = graph.nodes.get_mut(&formula.node_key).unwrap();
        let formula_kind = node
            .kind
            .as_any_mut()
            .downcast_mut::<FormulaNode>()
            .unwrap();
        formula_kind.expression = "b + c".to_string();
    }
    graph.refresh_node(&formula.node_key);

    let updated_inputs = &graph.nodes.get(&formula.node_key).unwrap().input_port_keys;
    assert_eq!(updated_inputs.len(), 2);
    assert_eq!(updated_inputs[0], port_b);
    assert_eq!(graph.ports.get(&updated_inputs[0]).unwrap().name, "b");
    assert_eq!(graph.ports.get(&updated_inputs[1]).unwrap().name, "c");
    assert!(!graph.ports.contains_key(&port_a));
    assert_eq!(
        graph.connections_in.get(&port_b),
        Some(&source.output_port_keys[0])
    );
}

#[test]
fn formula_program_roundtrips_through_json() {
    let mut project = Project::new();
    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let formula = graph.add_node(FormulaNode::from_expression("sqrt(16) + 2 ^ 3"), None);
        let print = graph.add_node(PrintNode, None);

        graph
            .add_connection(&start.output_port_keys[0], &print.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&formula.output_port_keys[0], &print.input_port_keys[1])
            .unwrap();
    }

    let program = compile(&mut project, &CompileSettings::new())
        .unwrap()
        .program;
    let json = program.to_json();
    let restored = Program::from_json(&json).unwrap();

    let mut executor = Executor::new(restored, ExecutorSettings::new());
    let mut outputs = Vec::new();
    while executor.is_running() {
        outputs.extend(executor.run(None).outputs);
    }
    assert_eq!(outputs, vec!["12.0"]);
}

#[test]
fn formula_node_switches_between_expression_and_math_function_modes() {
    let mut project = Project::new();
    let graph = project
        .assets
        .get_node_graph_mut(&project.entry_graph)
        .unwrap();

    let frequency_source = graph.add_node(FormulaNode::from_expression("2.5"), None);
    let formula = graph.add_node(FormulaNode::from_expression("sin(x) + freq"), None);
    let math_graph = graph.add_node(MathGraphNode, None);

    let x_port = formula.input_port_keys[0];
    let freq_port = formula.input_port_keys[1];
    let result_port = formula.output_port_keys[0];

    graph
        .add_connection(&frequency_source.output_port_keys[0], &freq_port)
        .unwrap();

    // Switch to function mode: x becomes parameter (removed as port), freq stays connected, output becomes `f: MathFunction`.
    {
        let node = graph.nodes.get_mut(&formula.node_key).unwrap();
        let formula_kind = node
            .kind
            .as_any_mut()
            .downcast_mut::<FormulaNode>()
            .unwrap();
        formula_kind.expression = "f(x) = sin(x) + freq".to_string();
    }
    graph.refresh_node(&formula.node_key);

    let updated_node = graph.nodes.get(&formula.node_key).unwrap();
    assert_eq!(updated_node.input_port_keys, vec![freq_port]);
    assert!(!graph.ports.contains_key(&x_port));
    assert_eq!(
        graph.connections_in.get(&freq_port),
        Some(&frequency_source.output_port_keys[0])
    );

    let function_output_port = updated_node.output_port_keys[0];
    assert_ne!(function_output_port, result_port);
    assert_eq!(graph.ports.get(&function_output_port).unwrap().name, "f");
    assert_eq!(
        graph
            .ports
            .get(&function_output_port)
            .unwrap()
            .compatability[0]
            .type_string(),
        "math_function"
    );

    // Function output connects directly into MathGraphNode.
    graph
        .add_connection(&function_output_port, &math_graph.input_port_keys[1])
        .unwrap();
}

#[test]
fn math_function_compiles_with_captured_inputs_and_roundtrips_json() {
    let mut project = Project::new();
    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let freq = graph.add_node(FormulaNode::from_expression("2.0"), None);
        let wave = graph.add_node(
            FormulaNode::from_expression("wave(x) = sin(x * freq) * amp"),
            None,
        );
        let print = graph.add_node(PrintNode, None);

        graph
            .set_port_value(wave.input_port_keys[1], Value::Float(3.0))
            .unwrap();
        graph
            .add_connection(&freq.output_port_keys[0], &wave.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&start.output_port_keys[0], &print.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&wave.output_port_keys[0], &print.input_port_keys[1])
            .unwrap();
    }

    let program = compile(&mut project, &CompileSettings::new())
        .unwrap()
        .program;
    let restored = Program::from_json(&program.to_json()).unwrap();

    let mut executor = Executor::new(restored, ExecutorSettings::new());
    let mut outputs = Vec::new();
    while executor.is_running() {
        outputs.extend(executor.run(None).outputs);
    }

    assert_eq!(outputs, vec!["wave(1 parameter(s))"]);
}

#[test]
fn show_math_graph_rejects_multi_parameter_function() {
    let mut project = Project::new();
    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let surface = graph.add_node(FormulaNode::from_expression("f(x, y) = x + y"), None);
        let math_graph = graph.add_node(MathGraphNode, None);

        graph
            .add_connection(&start.output_port_keys[0], &math_graph.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&surface.output_port_keys[0], &math_graph.input_port_keys[1])
            .unwrap();
    }

    let program = compile(&mut project, &CompileSettings::new())
        .unwrap()
        .program;
    let mut executor = Executor::new(program, ExecutorSettings::new());
    let mut runtime_error = None;
    while executor.is_running() {
        let output = executor.run(None);
        if output.error.is_some() {
            runtime_error = output.error;
            break;
        }
    }

    let error = runtime_error.expect("multi-parameter function should produce a runtime error");
    assert!(!executor.is_running());
    assert!(error.message.contains("single-variable"));
}

#[test]
fn refresh_node_disconnects_incompatible_connections_in_place() {
    let mut project = Project::new();
    let graph = project
        .assets
        .get_node_graph_mut(&project.entry_graph)
        .unwrap();

    // Same output port name "result", changing type from MathFunction -> Float.
    let formula = graph.add_node(FormulaNode::from_expression("result(x) = sin(x)"), None);
    let math_graph = graph.add_node(MathGraphNode, None);
    let print = graph.add_node(PrintNode, None);

    let output_port = formula.output_port_keys[0];
    graph
        .add_connection(&output_port, &math_graph.input_port_keys[1])
        .unwrap();
    graph
        .add_connection(&output_port, &print.input_port_keys[1])
        .unwrap();

    {
        let node = graph.nodes.get_mut(&formula.node_key).unwrap();
        node.kind
            .as_any_mut()
            .downcast_mut::<FormulaNode>()
            .unwrap()
            .set_expression("sin(x)");
    }
    graph.refresh_node(&formula.node_key);

    // MathGraphNode does not accept Float so its connection is removed; PrintNode still accepts Float.
    assert!(
        !graph
            .connections_in
            .contains_key(&math_graph.input_port_keys[1])
    );
    assert_eq!(
        graph.connections_in.get(&print.input_port_keys[1]),
        Some(&output_port)
    );

    // Changing ListNode value_type disconnects incompatible upstream Float wire.
    let float_source = graph.add_node(FormulaNode::from_expression("1.5"), None);
    let list = graph.add_node(ListNode::new(), None);
    {
        let node = graph.nodes.get_mut(&list.node_key).unwrap();
        node.kind
            .as_any_mut()
            .downcast_mut::<ListNode>()
            .unwrap()
            .value_type = "float".to_string();
    }
    graph.refresh_node(&list.node_key);
    let list_first_input = graph.nodes.get(&list.node_key).unwrap().input_port_keys[0];
    graph
        .add_connection(&float_source.output_port_keys[0], &list_first_input)
        .unwrap();

    {
        let node = graph.nodes.get_mut(&list.node_key).unwrap();
        node.kind
            .as_any_mut()
            .downcast_mut::<ListNode>()
            .unwrap()
            .value_type = "integer".to_string();
    }
    graph.refresh_node(&list.node_key);
    assert!(!graph.connections_in.contains_key(&list_first_input));
}

#[test]
fn formula_node_supports_diamond_dependencies_self_cycles_and_serialization() {
    // Diamond DAG: base -> left & right -> combined -> print
    let mut project = Project::new();
    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let base = graph.add_node(FormulaNode::from_expression("3"), None);
        let left = graph.add_node(FormulaNode::from_expression("a * 2"), None);
        let right = graph.add_node(FormulaNode::from_expression("b + 4"), None);
        let combined = graph.add_node(FormulaNode::from_expression("x + y"), None);
        let print = graph.add_node(PrintNode, None);

        graph
            .add_connection(&base.output_port_keys[0], &left.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&base.output_port_keys[0], &right.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&left.output_port_keys[0], &combined.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&right.output_port_keys[0], &combined.input_port_keys[1])
            .unwrap();
        graph
            .add_connection(&start.output_port_keys[0], &print.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&combined.output_port_keys[0], &print.input_port_keys[1])
            .unwrap();
    }
    assert_eq!(run_project_outputs(&mut project), vec!["13.0"]);

    // 1-node self-cycle fails cleanly.
    let mut self_cycle_project = Project::new();
    {
        let graph = self_cycle_project
            .assets
            .get_node_graph_mut(&self_cycle_project.entry_graph)
            .unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let loop_back = graph.add_node(FormulaNode::from_expression("a + 1"), None);
        let print = graph.add_node(PrintNode, None);

        graph
            .add_connection(
                &loop_back.output_port_keys[0],
                &loop_back.input_port_keys[0],
            )
            .unwrap();
        graph
            .add_connection(&start.output_port_keys[0], &print.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&loop_back.output_port_keys[0], &print.input_port_keys[1])
            .unwrap();
    }
    assert!(compile(&mut self_cycle_project, &CompileSettings::new()).is_err());

    // NodeGraph JSON roundtrip and node cloning preserve FormulaNode in both modes.
    let mut serial_project = Project::new();
    let graph = serial_project
        .assets
        .get_node_graph_mut(&serial_project.entry_graph)
        .unwrap();
    let expression_node = graph.add_node(FormulaNode::from_expression("a + b"), None);
    let function_node = graph.add_node(FormulaNode::from_expression("f(x) = sin(x) * k"), None);
    let copied_function_node = graph.create_node_copy(&function_node.node_key);
    assert_eq!(
        graph
            .nodes
            .get(&copied_function_node)
            .unwrap()
            .output_port_keys
            .len(),
        1
    );

    let restored = empower_engine::node_graph::NodeGraph::from_json(&graph.to_json()).unwrap();
    assert_eq!(
        restored
            .nodes
            .get(&expression_node.node_key)
            .unwrap()
            .input_port_keys
            .len(),
        2
    );
    assert_eq!(
        restored
            .nodes
            .get(&function_node.node_key)
            .unwrap()
            .input_port_keys
            .len(),
        1
    );
}

#[test]
fn loop_node_can_capture_counter_into_math_function() {
    let mut project = Project::new();
    {
        let graph = project
            .assets
            .get_node_graph_mut(&project.entry_graph)
            .unwrap();
        let start = graph.get_node_handle(graph.start_node_key);
        let loop_node = graph.add_node(LoopNode::ranged(), None);
        let function = graph.add_node(FormulaNode::from_expression("f(x) = x + offset"), None);
        let print = graph.add_node(PrintNode, None);

        graph
            .set_port_value(loop_node.input_port_keys[1], Value::Integer(0))
            .unwrap();
        graph
            .set_port_value(loop_node.input_port_keys[2], Value::Integer(1))
            .unwrap();
        graph
            .set_port_value(loop_node.input_port_keys[3], Value::Integer(2))
            .unwrap();

        graph
            .add_connection(&start.output_port_keys[0], &loop_node.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&loop_node.output_port_keys[0], &print.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&loop_node.output_port_keys[2], &function.input_port_keys[0])
            .unwrap();
        graph
            .add_connection(&function.output_port_keys[0], &print.input_port_keys[1])
            .unwrap();
    }

    assert_eq!(
        run_project_outputs(&mut project),
        vec!["f(1 parameter(s))", "f(1 parameter(s))"]
    );
}
