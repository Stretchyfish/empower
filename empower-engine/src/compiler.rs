use std::collections::{HashMap, HashSet};

use crate::assets::AssetId;
use crate::assets::Assets;
use crate::assets::LoadedAssets;
use crate::node_graph::Node;
use crate::node_graph::NodeGraph;
use crate::node_graph::Port;
use crate::node_graph::node::node_kind::{GetVariableNode, SetVariableNode};
use crate::node_graph::port;
use crate::node_graph::port::PortKind;
use crate::node_graph::variable::{
    VariableDefinition, VariableId, VariableReference, VariableScope,
};
use crate::node_graph::{NodeId, PortId};
use crate::project::{Project, ProjectState};
use crate::value::{Value, ValueType};

mod compile_meta;
pub use compile_meta::CompileMeta;

pub mod formula;

mod instructions;
pub use instructions::Instruction;
pub use instructions::InstructionAddress;
pub use instructions::InstructionSet;

mod compiler_context;
pub use compiler_context::CompilerContext;

use serde::{Deserialize, Serialize};

pub type RegisterAddress = i32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompiledInput {
    pub register: RegisterAddress,
    pub value_type: Option<ValueType>,
    pub is_connected: bool,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Program {
    pub entry_graph_id: AssetId,
    pub compiled_graphs: HashMap<AssetId, CompiledGraph>,
    pub loaded_assets: LoadedAssets,
}

pub struct ProgramCompileMeta {
    pub trace: HashMap<InstructionAddress, NodeId>,
}

impl Program {
    pub fn from_json(program_json: &str) -> Result<Program, serde_json::Error> {
        serde_json::from_str(program_json)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(&self).unwrap()
    }
}

pub struct CompileSettings {
    traced: bool,
}

impl CompileSettings {
    pub fn new() -> Self {
        Self { traced: false }
    }

    pub fn new_with_meta() -> Self {
        Self { traced: true }
    }
}

impl Default for CompileSettings {
    fn default() -> Self {
        Self::new()
    }
}

pub struct CompilePlan
// Instructions on how to compile a single node
{
    pub steps: Vec<CompilePlanStep>,
}

pub enum CompilePlanStep {
    Emit(Instruction),        // Add an instruction to the compiled graph
    CompileFromOutput(usize), // Compile nodes connected to the output port index // @TODO, maybe remove the index from the number, as it causes confusion in the compile code, if it has a CompileFromOutput, its obvious (maybe also find a better name)
    QueueGraph(AssetId),      // Compile this graph as part of the program
    Mark(&'static str),       // Give the next instruction address a name
    Jump(&'static str),       // Jump to a named instruction address
    JumpIfFalse(RegisterAddress, &'static str), // Jump to a named instruction address when the register is false
    JumpIfTrue(RegisterAddress, &'static str), // Jump to a named position when the register is true
}

pub struct CompileResult {
    pub program: Program,
    pub meta: Option<CompileMeta>,
}

pub fn compile(project: &mut Project, settings: &CompileSettings) -> Result<CompileResult, String> {
    let Some(entry_graph) = project.assets.get_node_graph(&project.entry_graph) else {
        return Err(format!(
            "Entry graph '{}' was not found",
            project.entry_graph
        ));
    };

    if !entry_graph.is_entry_graph() {
        return Err(format!(
            "Entry graph '{}' must start with a start node",
            entry_graph.name
        ));
    }

    let mut ctx = CompilerContext::new_with_graph_to_compile(project.entry_graph, settings.traced);

    loop {
        let next_graph_to_compile = ctx.get_next_graph_to_compile();

        if next_graph_to_compile.is_none() {
            break;
        }

        let next_graph_to_compile = next_graph_to_compile.unwrap();

        // project.assets.load_asset(&project.location, next_graph_to_compile); // Safety implementation in case it isn't loaded
        let result = compile_graph(&mut ctx, next_graph_to_compile, project);

        if result.is_err() {
            return Err(result.err().unwrap());
        }
    }

    // project.assets.load_assets(&project.location, ctx.get_assets_to_load() );

    Ok(CompileResult {
        program: ctx.get_program(project.entry_graph, project.assets.loaded_assets.clone()),
        meta: ctx.get_meta(), // This will be a none if not defined
    })
}

pub fn compile_graph(
    ctx: &mut CompilerContext,
    graph_id: AssetId,
    project: &Project,
) -> Result<(), String> {
    let node_graph = project.assets.get_node_graph(&graph_id).unwrap();
    let assets = &project.assets;

    check_node_graph_compile_integrity(node_graph)?;

    ctx.add_assets_to_load(detect_assets_to_preload(node_graph));

    let mut compiled_graph_context = CompiledGraphContext::new(graph_id);

    for variable in node_graph.variables.variables() {
        if compiled_graph_context
            .local_variable_registers
            .contains_key(&variable.id)
        {
            return Err(format!(
                "Duplicate local variable id {} ('{}') in graph '{}'",
                variable.id, variable.name, node_graph.name
            ));
        }
        if !variable.default_value.matches_type(variable.value_type) {
            return Err(format!(
                "Local variable '{}' ({}) has a default value that does not match type {}",
                variable.name, variable.id, variable.value_type
            ));
        }

        let register = compiled_graph_context.register_size;
        compiled_graph_context
            .local_variable_registers
            .insert(variable.id, register);
        compiled_graph_context
            .default_registers
            .push((register, variable.default_value.clone()));
        compiled_graph_context.register_size += 1;
    }

    if let Some(end_node_id) = node_graph.end_node_id
        && let Some(end_node) = node_graph.nodes.get(&end_node_id)
    {
        for port_id in &end_node.input_port_ids {
            if let Some(port) = node_graph.ports.get(port_id)
                && port.kind == PortKind::Data
            {
                let register = compiled_graph_context.register_size;
                compiled_graph_context.output_registers.push(register);
                if let Some(default_value) = port.value.clone().or_else(|| {
                    port.compatible_types
                        .first()
                        .copied()
                        .map(crate::value::ValueType::default_value)
                }) {
                    compiled_graph_context
                        .default_registers
                        .push((register, default_value));
                }
                compiled_graph_context.register_size += 1;
            }
        }
    }

    let compile_chain_result = compile_node_chain(
        &mut compiled_graph_context,
        assets,
        node_graph,
        &node_graph.start_node_id,
        &project.state,
    ); // This initiates the recursive process to compile the entire graph

    compile_chain_result?;

    if node_graph.end_node_id.is_some() {
        let end_address = compiled_graph_context.instructions.len();
        let ends_with_end = compiled_graph_context.instructions.last() == Some(&Instruction::End);
        let targeted_by_jump = compiled_graph_context
            .instructions
            .iter()
            .any(|instruction| {
                matches!(
                    instruction,
                    Instruction::Jump(target)
                        | Instruction::JumpIfFalse(target, _)
                        | Instruction::JumpIfTrue(target, _)
                        | Instruction::Fork(target)
                        if *target == end_address
                )
            });

        // Any execution path in a subgraph that finishes without triggering OutputsNode
        // simply ends its pointer without firing the caller's downstream trigger.
        if !ends_with_end || targeted_by_jump {
            compiled_graph_context.add_instruction(&node_graph.start_node_id, Instruction::EndFork);
        }
    } else {
        compiled_graph_context.add_instruction(&node_graph.start_node_id, Instruction::End);
    }

    ctx.add_more_graphs_to_build(&compiled_graph_context.additional_graphs_to_compile);

    let input_registers = collect_graph_input_registers(&compiled_graph_context, node_graph);

    let (compiled_graph, trace) = (
        CompiledGraph {
            register_size: compiled_graph_context.register_size,
            instructions: compiled_graph_context.instructions,
            input_registers,
            output_registers: compiled_graph_context.output_registers,
            default_registers: compiled_graph_context.default_registers,
        },
        compiled_graph_context.trace,
    );

    ctx.add_traced_data(graph_id, trace); // @TODO, improve this
    ctx.add_compiled_graph(graph_id, compiled_graph);

    Ok(())
}

fn compile_node_chain(
    ctx: &mut CompiledGraphContext,
    assets: &Assets,
    node_graph: &NodeGraph,
    node_id: &NodeId,
    project_state: &ProjectState,
) -> Result<(), String> {
    ctx.active_data_nodes.insert(*node_id);
    while let Some(other_node) =
        check_if_node_needs_another_node_compiled_first(ctx, node_id, node_graph)
    {
        if ctx.active_data_nodes.contains(&other_node) {
            ctx.active_data_nodes.remove(node_id);
            return Err(format!(
                "Cyclic data dependency detected involving node {}",
                other_node
            ));
        }

        if let Err(error) = compile_node_chain(ctx, assets, node_graph, &other_node, project_state)
        {
            ctx.active_data_nodes.remove(node_id);
            return Err(error);
        }
    }
    ctx.active_data_nodes.remove(node_id);

    let (node, inputs, outputs) = node_graph
        .get_node_input_output(*node_id)
        .expect("unable to compile node as something is wrong in node"); // @TODO, take a second look at this function

    let compiled_inputs = allocate_input_port_registers(ctx, node_id, &inputs, node_graph)?;
    let output_register_addresses = allocate_output_port_registers(ctx, &outputs);

    // Pure data nodes are only cached within a single execution node's pull so mutations
    // (such as variable writes or loop ticks) cannot cause later execution nodes to read
    // stale derived values.
    if is_execution_node(node_graph, node_id) {
        ctx.allocated_ports.retain(|port_id, _| {
            node_graph
                .ports
                .get(port_id)
                .is_some_and(|port| is_execution_node(node_graph, &port.node_id))
        });
    }

    if node_graph.end_node_id == Some(*node_id) {
        for (compiled_input, target_register) in
            compiled_inputs.iter().zip(ctx.output_registers.clone())
        {
            if compiled_input.register != target_register {
                ctx.add_instruction(
                    node_id,
                    Instruction::Copy(compiled_input.register, target_register),
                );
            }
        }
    }

    let node_compile_plan = match try_compile_variable_node(
        ctx,
        node_graph,
        node_id,
        node,
        &compiled_inputs,
        &output_register_addresses,
    )? {
        Some(plan) => plan,
        None => node.kind.compile(
            &compiled_inputs,
            &output_register_addresses,
            assets,
            project_state,
        )?,
    };

    let mut labels: HashMap<&'static str, InstructionAddress> = HashMap::new();
    let mut pending_jumps: HashMap<&'static str, Vec<InstructionAddress>> = HashMap::new();

    for step in node_compile_plan.steps {
        match step {
            CompilePlanStep::Emit(instruction) => ctx.add_instruction(node_id, instruction),
            CompilePlanStep::CompileFromOutput(port_index) => {
                compile_nodes_connected_to_port(
                    ctx,
                    assets,
                    node_graph,
                    &node.output_port_ids[port_index],
                    node_id,
                    project_state,
                )?;
            }
            CompilePlanStep::QueueGraph(graph_id) => {
                ctx.additional_graphs_to_compile.push(graph_id)
            }
            CompilePlanStep::Mark(label) => {
                if labels.contains_key(&label) {
                    return Err(format!("Compile plan defines label '{}' twice", label));
                }

                let instruction_address = ctx.get_next_instruction_address();
                labels.insert(label, instruction_address);

                if let Some(jumps_waiting_for_label) = pending_jumps.remove(&label) {
                    for jump_address in jumps_waiting_for_label {
                        ctx.patch_jump_instruction(&jump_address, &instruction_address);
                    }
                }
            }
            CompilePlanStep::Jump(label) => {
                if let Some(&destination_address) = labels.get(&label) {
                    ctx.add_instruction(node_id, Instruction::Jump(destination_address));
                } else {
                    let placeholder_address =
                        ctx.add_instruction_placeholder(node_id, Instruction::Jump(0));
                    pending_jumps
                        .entry(label)
                        .or_default()
                        .push(placeholder_address);
                }
            }
            CompilePlanStep::JumpIfFalse(register, label) => {
                if let Some(&destination_address) = labels.get(&label) {
                    ctx.add_instruction(
                        node_id,
                        Instruction::JumpIfFalse(destination_address, register),
                    );
                } else {
                    let placeholder_address = ctx.add_instruction_placeholder(
                        node_id,
                        Instruction::JumpIfFalse(0, register),
                    );
                    pending_jumps
                        .entry(label)
                        .or_default()
                        .push(placeholder_address);
                }
            }
            CompilePlanStep::JumpIfTrue(register, label) => {
                if let Some(&destination_address) = labels.get(&label) {
                    ctx.add_instruction(
                        node_id,
                        Instruction::JumpIfTrue(destination_address, register),
                    );
                } else {
                    let placeholder_address = ctx
                        .add_instruction_placeholder(node_id, Instruction::JumpIfTrue(0, register));
                    pending_jumps
                        .entry(label)
                        .or_default()
                        .push(placeholder_address);
                }
            }
        }
    }

    if let Some(label) = pending_jumps.keys().next() {
        return Err(format!(
            "Compile plan references undefined label '{}'",
            label
        ));
    }

    Ok(())
}

fn resolve_variable<'a>(
    ctx: &CompiledGraphContext,
    node_graph: &'a NodeGraph,
    node_label: &str,
    node_id: &NodeId,
    reference: Option<VariableReference>,
) -> Result<(&'a VariableDefinition, RegisterAddress), String> {
    let Some(reference) = reference else {
        return Err(format!(
            "{} variable node ({}) has no variable selected",
            node_label, node_id
        ));
    };

    match reference.scope {
        VariableScope::Local => {
            let Some(definition) = node_graph.variables.get(reference.variable_id) else {
                return Err(format!(
                    "{} variable node ({}) references missing local variable {}",
                    node_label, node_id, reference.variable_id
                ));
            };
            let Some(&variable_register) = ctx.local_variable_registers.get(&reference.variable_id)
            else {
                return Err(format!(
                    "Local variable '{}' ({}) has no allocated register",
                    definition.name, reference.variable_id
                ));
            };
            Ok((definition, variable_register))
        }
    }
}

fn data_ports_match_type(
    node_graph: &NodeGraph,
    port_ids: &[PortId],
    expected_type: ValueType,
) -> bool {
    let mut matched = false;
    for port_id in port_ids {
        let Some(port) = node_graph.ports.get(port_id) else {
            return false;
        };
        if port.kind != PortKind::Data {
            continue;
        }
        if matched || port.compatible_types != [expected_type] {
            return false;
        }
        matched = true;
    }
    matched
}

fn try_compile_variable_node(
    ctx: &CompiledGraphContext,
    node_graph: &NodeGraph,
    node_id: &NodeId,
    node: &Node,
    compiled_inputs: &[CompiledInput],
    output_register_addresses: &[RegisterAddress],
) -> Result<Option<CompilePlan>, String> {
    if let Some(get_node) = node.kind.as_any().downcast_ref::<GetVariableNode>() {
        let (definition, variable_register) =
            resolve_variable(ctx, node_graph, "Get", node_id, get_node.variable)?;

        if get_node.cached_value_type != Some(definition.value_type)
            || output_register_addresses.len() != 1
            || !data_ports_match_type(node_graph, &node.output_port_ids, definition.value_type)
        {
            return Err(format!(
                "Get variable node ({}) port type is out of sync with variable '{}'",
                node_id, definition.name
            ));
        }

        return Ok(Some(CompilePlan {
            steps: vec![CompilePlanStep::Emit(Instruction::Copy(
                variable_register,
                output_register_addresses[0],
            ))],
        }));
    }

    if let Some(set_node) = node.kind.as_any().downcast_ref::<SetVariableNode>() {
        let (definition, variable_register) =
            resolve_variable(ctx, node_graph, "Set", node_id, set_node.variable)?;

        if set_node.cached_value_type != Some(definition.value_type)
            || compiled_inputs.len() != 1
            || output_register_addresses.len() != 1
            || !data_ports_match_type(node_graph, &node.input_port_ids, definition.value_type)
            || !data_ports_match_type(node_graph, &node.output_port_ids, definition.value_type)
        {
            return Err(format!(
                "Set variable node ({}) port type is out of sync with variable '{}'",
                node_id, definition.name
            ));
        }

        let input_register = compiled_inputs[0].register;
        let snapshot_output_register = output_register_addresses[0];

        return Ok(Some(CompilePlan {
            steps: vec![
                CompilePlanStep::Emit(Instruction::Copy(input_register, variable_register)),
                CompilePlanStep::Emit(Instruction::Copy(input_register, snapshot_output_register)),
                CompilePlanStep::CompileFromOutput(0),
            ],
        }));
    }

    Ok(None)
}

fn check_node_graph_compile_integrity(node_graph: &NodeGraph) -> Result<(), String> {
    for (port_id, port) in &node_graph.ports {
        match port.kind {
            PortKind::Execution => {
                continue;
            }
            PortKind::Data => {}
        }

        if port.compatible_types.is_empty()
        // @TODO, this function might not even be needed anymore, due to new implementation
        {
            return Err(format!(
                "Port ({}), does not contain compatible types",
                port_id
            ));
        }
    }

    Ok(())
}

fn detect_assets_to_preload(node_graph: &NodeGraph) -> Vec<AssetId> {
    let mut asset_to_load = Vec::new();

    for port in node_graph.ports.values() {
        if port.value.is_none() {
            continue;
        }

        if let Value::Image(assset_id) = port.value.as_ref().unwrap()
            && assset_id.is_some()
        {
            asset_to_load.push(assset_id.unwrap());
        }
    }

    for variable in node_graph.variables.variables() {
        if let Value::Image(Some(asset_id)) = &variable.default_value {
            asset_to_load.push(*asset_id);
        }
    }

    asset_to_load
}

fn compile_nodes_connected_to_port(
    ctx: &mut CompiledGraphContext,
    assets: &Assets,
    node_graph: &NodeGraph,
    port_id: &PortId,
    node_id: &NodeId,
    project_state: &ProjectState,
) -> Result<(), String> {
    let connected_nodes = get_nodes_connected_to_port(*port_id, node_graph);

    for (index, connected_node_id) in connected_nodes.iter().enumerate() {
        if index == connected_nodes.len() - 1 {
            compile_node_chain(ctx, assets, node_graph, connected_node_id, project_state)?;
            continue;
        }

        ctx.add_instruction(node_id, Instruction::Fork(ctx.instructions.len() + 2));
        let jump_instruction_address =
            ctx.add_instruction_placeholder(node_id, Instruction::Jump(0));

        compile_node_chain(ctx, assets, node_graph, connected_node_id, project_state)?;

        ctx.add_instruction(node_id, Instruction::EndFork);

        ctx.patch_jump_instruction(&jump_instruction_address, &ctx.instructions.len());
    }

    if connected_nodes.len() > 1 {
        ctx.add_instruction(node_id, Instruction::Join);
    }

    Ok(())
}

fn get_nodes_connected_to_port(port_id: PortId, node_graph: &NodeGraph) -> Vec<NodeId> {
    let ports_connected_port = node_graph.connections_out.get(&port_id);

    if ports_connected_port.is_none() {
        return Vec::new();
    }

    let ports_connected_port = ports_connected_port.unwrap();

    let mut nodes_connected = Vec::with_capacity(ports_connected_port.len());

    for port in ports_connected_port {
        nodes_connected.push(node_graph.ports.get(port).unwrap().node_id);
    }

    nodes_connected
}

fn check_if_node_needs_another_node_compiled_first(
    ctx: &mut CompiledGraphContext,
    node_id: &NodeId,
    node_graph: &NodeGraph,
) -> Option<NodeId> {
    let input_port_ids = &node_graph.nodes.get(node_id).unwrap().input_port_ids;

    for input_port_id in input_port_ids {
        if !node_graph.connections_in.contains_key(input_port_id) {
            continue;
        }

        match node_graph.ports.get(input_port_id).unwrap().kind {
            PortKind::Execution => {
                continue;
            }
            PortKind::Data => {}
        }

        let connected_output_port_id = node_graph.connections_in.get(input_port_id).unwrap();

        if ctx.allocated_ports.contains_key(connected_output_port_id) {
            continue;
        }

        let output_port = node_graph.ports.get(connected_output_port_id).unwrap();

        if is_execution_node(node_graph, &output_port.node_id) {
            continue;
        }

        return Some(output_port.node_id);
    }

    None
}

fn is_execution_node(node_graph: &NodeGraph, node_id: &NodeId) -> bool {
    let Some(node) = node_graph.nodes.get(node_id) else {
        return false;
    };

    node.input_port_ids
        .iter()
        .chain(node.output_port_ids.iter())
        .any(|port_id| {
            node_graph
                .ports
                .get(port_id)
                .is_some_and(|port| port.kind == PortKind::Execution)
        })
}

fn collect_graph_input_registers(
    ctx: &CompiledGraphContext,
    node_graph: &NodeGraph,
) -> Vec<RegisterAddress> {
    let Some(start_node) = node_graph.nodes.get(&node_graph.start_node_id) else {
        return Vec::new();
    };

    start_node
        .output_port_ids
        .iter()
        .filter_map(|port_id| {
            let port = node_graph.ports.get(port_id)?;
            if port.kind != PortKind::Data {
                return None;
            }
            ctx.allocated_ports.get(port_id).copied()
        })
        .collect()
}

fn allocate_input_port_registers(
    ctx: &mut CompiledGraphContext,
    node_id: &NodeId,
    ports: &[&Port],
    node_graph: &NodeGraph,
) -> Result<Vec<CompiledInput>, String> {
    let mut compiled_inputs = Vec::with_capacity(ports.len());

    for port in ports {
        match port.kind {
            port::PortKind::Execution => {
                continue;
            }
            port::PortKind::Data => {}
        }

        if !node_graph.connections_in.contains_key(&port.id) {
            let default_value = port.value.as_ref().ok_or_else(|| {
                format!(
                    "Unconnected input port '{}' ({}) on node {} has no valid value",
                    port.name, port.id, node_id
                )
            })?;

            let register = if let Some(&existing) = ctx.allocated_ports.get(&port.id) {
                existing
            } else {
                let allocated = ctx.register_size;
                ctx.allocated_ports.insert(port.id, allocated);
                ctx.register_size += 1;
                allocated
            };

            ctx.add_instruction(
                node_id,
                Instruction::SetConst(register, default_value.clone()),
            );

            compiled_inputs.push(CompiledInput {
                register,
                value_type: port.single_compatible_type(),
                is_connected: false,
            });

            continue;
        }

        let connected_output_port_id = node_graph.connections_in.get(&port.id).unwrap();
        let connected_output_port = node_graph.ports.get(connected_output_port_id).unwrap();

        if !connected_output_port.compatible_with(port) {
            return Err(format!(
                "Incompatible connection into port '{}' ({}) on node {}",
                port.name, port.id, node_id
            ));
        }

        let value_type = connected_output_port.resolved_connection_type(port);

        let register_address =
            if let Some(&already_allocated) = ctx.allocated_ports.get(connected_output_port_id) {
                already_allocated
            } else {
                // Pre-allocate an execution producer's output register so sample-on-trigger
                // branches can read its latest value (falling back to its default before first tick).
                let allocated = ctx.register_size;
                ctx.allocated_ports
                    .insert(*connected_output_port_id, allocated);
                ctx.register_size += 1;
                allocated
            };

        if is_execution_node(node_graph, &connected_output_port.node_id)
            && connected_output_port.node_id != node_graph.start_node_id
            && !ctx
                .default_registers
                .iter()
                .any(|(register, _)| *register == register_address)
            && let Some(default_value) = connected_output_port.value.clone().or_else(|| {
                connected_output_port
                    .compatible_types
                    .first()
                    .copied()
                    .map(crate::value::ValueType::default_value)
            })
        {
            ctx.default_registers
                .push((register_address, default_value));
        }

        compiled_inputs.push(CompiledInput {
            register: register_address,
            value_type,
            is_connected: true,
        });
    }

    Ok(compiled_inputs)
}

fn allocate_output_port_registers(
    ctx: &mut CompiledGraphContext,
    ports: &Vec<&Port>,
) -> Vec<RegisterAddress> {
    let mut output_registers = Vec::with_capacity(ports.len());

    for port in ports {
        match port.kind {
            port::PortKind::Execution => {
                continue;
            }
            port::PortKind::Data => {}
        }

        let register_address = if let Some(&existing) = ctx.allocated_ports.get(&port.id) {
            existing
        } else {
            let allocated = ctx.register_size;
            ctx.allocated_ports.insert(port.id, allocated);
            ctx.register_size += 1;
            allocated
        };

        output_registers.push(register_address);
    }

    output_registers
}

#[derive(Clone)]
pub struct CompiledGraphContext {
    pub graph_id: AssetId,
    pub allocated_ports: HashMap<PortId, RegisterAddress>,
    pub local_variable_registers: HashMap<VariableId, RegisterAddress>,
    pub active_data_nodes: HashSet<NodeId>,

    pub register_size: i32,
    pub instructions: Vec<Instruction>,
    pub output_registers: Vec<RegisterAddress>,
    pub default_registers: Vec<(RegisterAddress, Value)>,

    pub additional_graphs_to_compile: Vec<AssetId>,

    pub trace: HashMap<InstructionAddress, NodeId>, // @TODO, decide if this should be optional, or not get added by default
}

impl CompiledGraphContext {
    pub fn new(graph_id: AssetId) -> Self {
        Self {
            graph_id,
            allocated_ports: HashMap::new(),
            local_variable_registers: HashMap::new(),
            active_data_nodes: HashSet::new(),

            register_size: 0,
            instructions: Vec::new(),
            output_registers: Vec::new(),
            default_registers: Vec::new(),

            additional_graphs_to_compile: Vec::new(),

            trace: HashMap::new(),
        }
    }

    pub fn add_instruction(&mut self, node_id: &NodeId, instruction: Instruction) {
        self.instructions.push(instruction);
        self.trace.insert(self.instructions.len() - 1, *node_id);
    }

    pub fn add_instruction_placeholder(
        &mut self,
        node_id: &NodeId,
        instruction: Instruction,
    ) -> InstructionAddress {
        let instruction_address = self.instructions.len();
        self.instructions.push(instruction);

        self.trace.insert(instruction_address, *node_id);

        instruction_address
    }

    pub fn patch_jump_instruction(
        &mut self,
        patch_instruction_address: &InstructionAddress,
        new_jump_address: &InstructionAddress,
    ) {
        match &mut self.instructions[*patch_instruction_address] {
            Instruction::Jump(instruction_address) => *instruction_address = *new_jump_address,
            Instruction::JumpIfFalse(instruction_address, _) => {
                *instruction_address = *new_jump_address
            }
            Instruction::JumpIfTrue(instruction_address, _) => {
                *instruction_address = *new_jump_address
            }
            _ => todo!(),
        }
    }

    pub fn get_latest_instruction_address(&self) -> InstructionAddress {
        if self.instructions.is_empty() {
            return 0;
        }

        self.instructions.len() - 1
    }

    pub fn get_next_instruction_address(&self) -> InstructionAddress {
        self.instructions.len()
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct CompiledGraph {
    pub register_size: i32,
    pub instructions: Vec<Instruction>,
    #[serde(default)]
    pub input_registers: Vec<RegisterAddress>,
    #[serde(default)]
    pub output_registers: Vec<RegisterAddress>,
    #[serde(default)]
    pub default_registers: Vec<(RegisterAddress, Value)>,
}

impl CompiledGraph {
    pub fn new() -> Self {
        Self {
            register_size: 0,
            instructions: Vec::new(),
            input_registers: Vec::new(),
            output_registers: Vec::new(),
            default_registers: Vec::new(),
        }
    }

    pub fn from(register_size: i32, instructions: Vec<Instruction>) -> Self {
        Self {
            register_size,
            instructions,
            input_registers: Vec::new(),
            output_registers: Vec::new(),
            default_registers: Vec::new(),
        }
    }

    pub fn from_compiled_graph_context(ctx: CompiledGraphContext) -> Self {
        Self {
            register_size: ctx.register_size,
            instructions: ctx.instructions,
            input_registers: Vec::new(),
            output_registers: Vec::new(),
            default_registers: ctx.default_registers,
        }
    }
}

impl Default for CompiledGraph {
    fn default() -> Self {
        Self::new()
    }
}
