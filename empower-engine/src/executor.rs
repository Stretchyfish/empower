use egui_plot::{Legend, Line, Plot, PlotPoints};
use std::collections::HashMap;

use crate::{
    assets::AssetId,
    compiler::{
        CompiledGraph, Instruction, Program, RegisterAddress,
        formula::{MathFunction, evaluate_formula},
    },
    value::Value,
};

mod executor_settings;
pub use executor_settings::ExecutorSettings;

mod executor_output;
pub use executor_output::ExecuteUnit;
pub use executor_output::ExecutorOutput;

mod runtime_error;
pub use runtime_error::{RuntimeError, RuntimeErrorKind};

mod window_manager;
use window_manager::WindowManager;

type FrameId = u64;
type PointerId = u64;

type InstructionAddress = usize;

const MAX_CALL_DEPTH: usize = 64;

pub struct Executor {
    program: Program,
    pub settings: ExecutorSettings,
    window_manager: WindowManager,

    frames: Vec<GraphFrame>,
    next_frame_id: FrameId,
    last_error: Option<RuntimeError>,
}

impl Executor {
    pub fn new(program: Program, settings: ExecutorSettings) -> Self {
        let entry_compiled_graph = program.compiled_graphs.get(&program.entry_graph_id);
        let initial_frame =
            GraphFrame::new(1, program.entry_graph_id, entry_compiled_graph, None, 0);

        Self {
            program,

            settings,
            window_manager: WindowManager::new(),

            frames: vec![initial_frame],
            next_frame_id: 2,
            last_error: None,
        }
    }

    pub fn is_running(&self) -> bool {
        !self.frames.is_empty()
    }

    pub fn last_error(&self) -> Option<&RuntimeError> {
        self.last_error.as_ref()
    }

    fn halt_with_error(
        &mut self,
        execution_output: &mut ExecutorOutput,
        graph_id: AssetId,
        instruction_address: InstructionAddress,
        kind: RuntimeErrorKind,
    ) {
        let error = RuntimeError::new(graph_id, instruction_address, kind);
        self.last_error = Some(error.clone());
        execution_output.error = Some(error);
        self.frames.clear();
    }

    pub fn run(&mut self, mut ui: Option<&mut egui::Ui>) -> ExecutorOutput {
        let mut execution_output = ExecutorOutput::new(); // @TODO, sice of instructions can be preallocated to the number of pointers

        if self.frames.is_empty() {
            return execution_output;
        }

        let mut execution_actions = Vec::new();
        let mut runtime_failure: Option<(AssetId, InstructionAddress, RuntimeErrorKind)> = None;

        'frame_loop: for frame in self.frames.iter_mut() {
            let Some(graph) = self.program.compiled_graphs.get(&frame.graph_id) else {
                runtime_failure = Some((
                    frame.graph_id,
                    0,
                    RuntimeErrorKind::MissingAsset(format!(
                        "Compiled graph '{}' was not found",
                        frame.graph_id
                    )),
                ));
                break 'frame_loop;
            };

            let time_now = std::time::Instant::now();

            for pointer in frame.pointers.iter_mut() {
                match &pointer.state // @TODO, consider moving this state bahavior into the instructions
                {
                    InstructionPointerState::Running => {},
                    InstructionPointerState::WaitingForFrame(_) => continue,
                    InstructionPointerState::Sleeping(time_wake) =>
                    {
                        if time_now < *time_wake
                        {
                            execution_output.execute_units.push( ExecuteUnit {
                                                                        graph_id: frame.graph_id,
                                                                        instruction_address: pointer.next_address.saturating_sub(1)
                                                                        }
                                                                    ); // @TODo, look into if this can be done in another way
                            continue;
                        }

                        pointer.state = InstructionPointerState::Running;
                    },
                    InstructionPointerState::ShowImage( window_name, image_asset_id ) =>
                    {
                        let Some(egui_ui) = ui.as_deref_mut() else {
                            runtime_failure = Some((
                                frame.graph_id,
                                pointer.next_address.saturating_sub(1),
                                RuntimeErrorKind::Internal(
                                    "ShowImage requires a GUI context".to_string(),
                                ),
                            ));
                            break 'frame_loop;
                        };

                        let image = if let Some(asset_id) = image_asset_id {
                            match self.program.loaded_assets.loaded_images.get(asset_id) {
                                Some(image) => Some(image),
                                None => {
                                    runtime_failure = Some((
                                        frame.graph_id,
                                        pointer.next_address.saturating_sub(1),
                                        RuntimeErrorKind::MissingAsset(format!(
                                            "Image asset '{}' is not loaded",
                                            asset_id
                                        )),
                                    ));
                                    break 'frame_loop;
                                }
                            }
                        } else {
                            None
                        };

                        let mut window_got_closed = false;
                        egui_ui.show_viewport_immediate(
                            egui::ViewportId::from_hash_of(window_name.clone()),
                            egui::ViewportBuilder::default()
                                .with_title(window_name)
                                .with_inner_size([600.0, 400.0]),
                            |ui, _class| {
                                window_got_closed = ui.input(|i| i.viewport().close_requested());

                                if let Some(image) = image {
                                    let image_texture =
                                        ui.load_texture("image", image.clone(), Default::default());
                                    ui.image(&image_texture);
                                }
                            },
                        );

                        if !window_got_closed {
                            continue;
                        }

                        self.window_manager.remove_window(window_name);
                        pointer.state = InstructionPointerState::Running;
                    },
                    InstructionPointerState::ShowMathGraph( window_name, content ) =>
                    {
                        let Some(egui_ui) = ui.as_deref_mut() else {
                            runtime_failure = Some((
                                frame.graph_id,
                                pointer.next_address.saturating_sub(1),
                                RuntimeErrorKind::Internal(
                                    "ShowMathGraph requires a GUI context".to_string(),
                                ),
                            ));
                            break 'frame_loop;
                        };

                        let mut window_got_closed = false;
                        egui_ui.show_viewport_immediate(
                            egui::ViewportId::from_hash_of(window_name.clone()),
                            egui::ViewportBuilder::default()
                                .with_title(window_name)
                                .with_inner_size([600.0, 400.0]),
                            |ui, _class| {
                                window_got_closed = ui.input(|i| i.viewport().close_requested());

                                let mut plot = Plot::new(window_name).legend(Legend::default());
                                if matches!(content, MathGraphContent::Function(_)) {
                                    plot = plot
                                        .default_x_bounds(-10.0, 10.0)
                                        .default_y_bounds(-10.0, 10.0);
                                }

                                plot.show(ui, |plot_ui| match content {
                                    MathGraphContent::Points(points) => {
                                        plot_ui.line(Line::new(
                                            "Graph",
                                            PlotPoints::from(points.clone()),
                                        ));
                                    }
                                    MathGraphContent::Function(function) => {
                                        let bounds = plot_ui.plot_bounds();
                                        let (minimum_x, maximum_x) = if bounds.is_valid_x() {
                                            (*bounds.range_x().start(), *bounds.range_x().end())
                                        } else {
                                            (-10.0, 10.0)
                                        };
                                        let samples = sample_math_function(
                                            function, minimum_x, maximum_x, 512,
                                        );
                                        plot_ui.line(Line::new(
                                            function.name.clone(),
                                            PlotPoints::from(samples),
                                        ));
                                    }
                                });
                            },
                        );

                        if !window_got_closed {
                            continue;
                        }

                        self.window_manager.remove_window(window_name);
                        pointer.state = InstructionPointerState::Running;
                    }
                }

                let instruction_address = pointer.next_address;
                let Some(next_instruction) = graph.instructions.get(instruction_address) else {
                    runtime_failure = Some((
                        frame.graph_id,
                        instruction_address,
                        RuntimeErrorKind::Internal(format!(
                            "Instruction address {} is out of bounds",
                            instruction_address
                        )),
                    ));
                    break 'frame_loop;
                };

                let step_result = execute_instruction(
                    next_instruction,
                    &self.program,
                    &mut self.window_manager,
                    &mut self.next_frame_id,
                    frame.id,
                    frame.call_depth,
                    &mut frame.value_registers,
                    pointer,
                    ui.is_some(),
                    &mut execution_output,
                    &mut execution_actions,
                );

                match step_result {
                    Ok(StepControl::Advance) => {}
                    Ok(StepControl::ContinueWithoutIncrement) => continue,
                    Err(kind) => {
                        runtime_failure = Some((frame.graph_id, instruction_address, kind));
                        break 'frame_loop;
                    }
                }

                if let Some(artificial_delay) = self.settings.artificial_delay
                    && !matches!(pointer.state, InstructionPointerState::WaitingForFrame(_))
                {
                    let wake_time = match pointer.state {
                        InstructionPointerState::Sleeping(instant) => {
                            instant.checked_add(artificial_delay)
                        }
                        _ => std::time::Instant::now().checked_add(artificial_delay),
                    };

                    let Some(wake_time) = wake_time else {
                        runtime_failure = Some((
                            frame.graph_id,
                            instruction_address,
                            RuntimeErrorKind::InvalidInput(
                                "Wait duration overflowed the system clock".to_string(),
                            ),
                        ));
                        break 'frame_loop;
                    };

                    pointer.state = InstructionPointerState::Sleeping(wake_time);
                }

                execution_output.execute_units.push(ExecuteUnit {
                    graph_id: frame.graph_id,
                    instruction_address,
                });
                pointer.next_address += 1;
            }
        }

        if let Some((graph_id, instruction_address, kind)) = runtime_failure {
            self.halt_with_error(&mut execution_output, graph_id, instruction_address, kind);
            return execution_output;
        }

        for action in execution_actions {
            match action {
                ExecutionAction::AddFrame(new_frame) => {
                    self.frames.push(new_frame);
                }
                ExecutionAction::AddPointer(
                    frame_id,
                    parent_pointer_id,
                    start_instruction_address,
                ) => {
                    if let Some(frame) = self.frames.iter_mut().find(|frame| frame.id == frame_id) {
                        if let Some(parent_pointer) = frame
                            .pointers
                            .iter_mut()
                            .find(|pointer| pointer.id == parent_pointer_id)
                        {
                            parent_pointer.active_children += 1;
                        }
                        frame.spawn_child_pointer(start_instruction_address, parent_pointer_id);
                    }
                }
                ExecutionAction::RemovePointer(frame_id, pointer_id) => {
                    self.remove_pointer_by_id(frame_id, pointer_id);
                }
                ExecutionAction::ReturnOutputs {
                    frame_id,
                    pointer_id,
                    values,
                } => {
                    // Take `caller` before removing the pointer so `remove_pointer_by_id`
                    // knows this frame returned normally rather than exiting abnormally.
                    let caller = self
                        .frames
                        .iter_mut()
                        .find(|frame| frame.id == frame_id)
                        .and_then(|frame| frame.caller.take());

                    if let Some(caller) = caller
                        && let Some(caller_frame) = self
                            .frames
                            .iter_mut()
                            .find(|frame| frame.id == caller.frame_id)
                    {
                        for (register_address, value) in
                            caller.output_registers.into_iter().zip(values)
                        {
                            caller_frame.value_registers.insert(register_address, value);
                        }
                        if let Some(waiting_pointer) =
                            caller_frame.pointers.iter_mut().find(|pointer| {
                                matches!(
                                    pointer.state,
                                    InstructionPointerState::WaitingForFrame(id) if id == frame_id
                                )
                            })
                        {
                            waiting_pointer.state = InstructionPointerState::Running;
                        }
                    }

                    self.remove_pointer_by_id(frame_id, pointer_id);
                }
            }
        }

        execution_output
    }

    fn remove_pointer_by_id(&mut self, frame_id: FrameId, pointer_id: PointerId) {
        let Some(frame_position) = self.frames.iter().position(|frame| frame.id == frame_id) else {
            return;
        };

        let frame = &mut self.frames[frame_position];
        let Some(pointer_position) = frame
            .pointers
            .iter()
            .position(|pointer| pointer.id == pointer_id)
        else {
            return;
        };

        let removed_pointer = frame.pointers.remove(pointer_position);

        if let Some(parent_id) = removed_pointer.parent
            && let Some(parent_pointer) = frame
                .pointers
                .iter_mut()
                .find(|pointer| pointer.id == parent_id)
        {
            parent_pointer.active_children = parent_pointer.active_children.saturating_sub(1);
        }

        if frame.pointers.is_empty() {
            let removed_frame = self.frames.remove(frame_position);
            if let Some(caller) = removed_frame.caller {
                if caller.output_registers.is_empty() {
                    // Subgraphs with no data outputs (including legacy StartNode graphs with
                    // `end_node_key: None`) can return via `Instruction::Return` and resume
                    // the caller cleanly.
                    if let Some(caller_frame) = self
                        .frames
                        .iter_mut()
                        .find(|frame| frame.id == caller.frame_id)
                        && let Some(waiting_pointer) =
                            caller_frame.pointers.iter_mut().find(|pointer| {
                                matches!(
                                    pointer.state,
                                    InstructionPointerState::WaitingForFrame(id) if id == frame_id
                                )
                            })
                    {
                        waiting_pointer.state = InstructionPointerState::Running;
                    }
                } else {
                    // If the child exited without emitting required outputs, stop the waiting
                    // caller pointer rather than continuing with uninitialized output registers.
                    let waiting_pointer_id = self
                        .frames
                        .iter()
                        .find(|frame| frame.id == caller.frame_id)
                        .and_then(|caller_frame| {
                            caller_frame.pointers.iter().find_map(|pointer| {
                                matches!(
                                    pointer.state,
                                    InstructionPointerState::WaitingForFrame(id) if id == frame_id
                                )
                                .then_some(pointer.id)
                            })
                        });

                    if let Some(waiting_pointer_id) = waiting_pointer_id {
                        self.remove_pointer_by_id(caller.frame_id, waiting_pointer_id);
                    }
                }
            }
        }
    }
}

enum StepControl {
    Advance,
    ContinueWithoutIncrement,
}

#[allow(clippy::too_many_arguments)]
fn execute_instruction(
    instruction: &Instruction,
    program: &Program,
    window_manager: &mut WindowManager,
    next_frame_id: &mut FrameId,
    frame_id: FrameId,
    call_depth: usize,
    value_registers: &mut HashMap<i32, Value>,
    pointer: &mut InstructionPointer,
    has_ui: bool,
    execution_output: &mut ExecutorOutput,
    execution_actions: &mut Vec<ExecutionAction>,
) -> Result<StepControl, RuntimeErrorKind> {
    match instruction {
        Instruction::SetConst(register_address, value) => {
            value_registers.insert(*register_address, value.clone());
        }
        Instruction::Copy(from_register_address, to_register_address) => {
            let copied = read_register(value_registers, from_register_address, "Copy")?.clone();
            value_registers.insert(*to_register_address, copied);
        }
        Instruction::CreateList(list_element_register_addresses, to_register_address) => {
            let mut elements = Vec::with_capacity(list_element_register_addresses.len());

            for register_address in list_element_register_addresses {
                let element =
                    read_register(value_registers, register_address, "CreateList")?.clone();
                elements.push(element);
            }

            value_registers.insert(*to_register_address, Value::List(elements));
        }
        Instruction::Jump(instruction_address) => {
            pointer.next_address = *instruction_address;
            return Ok(StepControl::ContinueWithoutIncrement);
        }
        Instruction::Print(register_address) => {
            let text = read_register(value_registers, register_address, "Print")?.to_string();
            println!("{}", text);

            execution_output.outputs.push(text);
        }
        Instruction::Return => {
            execution_actions.push(ExecutionAction::RemovePointer(frame_id, pointer.id));
        }
        Instruction::ReturnOutputs(output_register_addresses) => {
            let mut values = Vec::with_capacity(output_register_addresses.len());
            for register_address in output_register_addresses {
                values.push(
                    read_register(value_registers, register_address, "ReturnOutputs")?.clone(),
                );
            }
            execution_actions.push(ExecutionAction::ReturnOutputs {
                frame_id,
                pointer_id: pointer.id,
                values,
            });
        }
        Instruction::JumpIfFalse(instruction_address, register_address) => {
            if !read_bool_register(value_registers, register_address, "JumpIfFalse")? {
                pointer.next_address = *instruction_address;
                return Ok(StepControl::ContinueWithoutIncrement);
            }
        }
        Instruction::Wait(register_address) => {
            let seconds = read_f32_register(value_registers, register_address, "Wait")?;
            let duration = std::time::Duration::try_from_secs_f32(seconds).map_err(|_| {
                RuntimeErrorKind::InvalidInput(format!(
                    "Wait duration must be a valid non-negative duration, got {}",
                    seconds
                ))
            })?;
            let wake_time = std::time::Instant::now()
                .checked_add(duration)
                .ok_or_else(|| {
                    RuntimeErrorKind::InvalidInput(format!(
                        "Wait duration {} seconds is too large",
                        seconds
                    ))
                })?;
            pointer.state = InstructionPointerState::Sleeping(wake_time);
        }
        Instruction::CallGraph {
            graph_id,
            input_registers,
            output_registers,
        } => {
            if call_depth + 1 > MAX_CALL_DEPTH {
                return Err(RuntimeErrorKind::Internal(format!(
                    "Maximum subgraph call depth ({}) exceeded",
                    MAX_CALL_DEPTH
                )));
            }

            let Some(compiled_child) = program.compiled_graphs.get(graph_id) else {
                return Err(RuntimeErrorKind::MissingAsset(format!(
                    "Compiled graph '{}' was not found",
                    graph_id
                )));
            };

            if input_registers.len() != compiled_child.input_registers.len() {
                return Err(RuntimeErrorKind::Internal(format!(
                    "SubGraph '{}' expected {} input(s), got {}",
                    graph_id,
                    compiled_child.input_registers.len(),
                    input_registers.len()
                )));
            }

            let child_frame_id = *next_frame_id;
            *next_frame_id += 1;

            let mut child_frame = GraphFrame::new(
                child_frame_id,
                *graph_id,
                Some(compiled_child),
                Some(CallerContinuation {
                    frame_id,
                    output_registers: output_registers.clone(),
                }),
                call_depth + 1,
            );

            for (caller_register, child_register) in input_registers
                .iter()
                .zip(compiled_child.input_registers.iter())
            {
                let value = read_register(value_registers, caller_register, "CallGraph")?.clone();
                child_frame.value_registers.insert(*child_register, value);
            }

            pointer.state = InstructionPointerState::WaitingForFrame(child_frame_id);
            execution_actions.push(ExecutionAction::AddFrame(child_frame));
        }
        Instruction::ShowImage(register_address) => {
            let image_asset_id =
                read_asset_id_register(value_registers, register_address, "ShowImage")?;
            if let Some(asset_id) = image_asset_id
                && !program.loaded_assets.loaded_images.contains_key(&asset_id)
            {
                return Err(RuntimeErrorKind::MissingAsset(format!(
                    "Image asset '{}' is not loaded",
                    asset_id
                )));
            }
            if !has_ui {
                return Err(RuntimeErrorKind::Internal(
                    "ShowImage requires a GUI context".to_string(),
                ));
            }

            let window_name = window_manager.add_new_window("show image".to_string());
            pointer.state = InstructionPointerState::ShowImage(window_name, image_asset_id);
        }
        Instruction::Fork(instruction_address) => {
            execution_actions.push(ExecutionAction::AddPointer(
                frame_id,
                pointer.id,
                *instruction_address,
            ));
        }
        Instruction::Join => {
            if pointer.active_children > 0 {
                return Ok(StepControl::ContinueWithoutIncrement);
            }
        }
        Instruction::ShowMathGraph(register_address) => {
            let content = match read_register(value_registers, register_address, "ShowMathGraph")? {
                Value::List(list) => {
                    let mut points = Vec::with_capacity(list.len());
                    for point_value in list {
                        match point_value {
                            Value::Point2d(x, y) => points.push([*x as f64, *y as f64]),
                            other => {
                                return Err(RuntimeErrorKind::InvalidInput(format!(
                                    "ShowMathGraph list elements must be point2d, got '{}'",
                                    other.type_string()
                                )));
                            }
                        }
                    }
                    MathGraphContent::Points(points)
                }
                Value::MathFunction(function) => {
                    if function.parameter_count != 1 {
                        return Err(RuntimeErrorKind::InvalidInput(format!(
                            "ShowMathGraph only supports single-variable functions, got '{}' with {} parameters",
                            function.name, function.parameter_count
                        )));
                    }
                    MathGraphContent::Function(function.clone())
                }
                other => {
                    return Err(RuntimeErrorKind::TypeMismatch {
                        expected: "list or math_function",
                        actual: other.type_string(),
                    });
                }
            };

            if !has_ui {
                return Err(RuntimeErrorKind::Internal(
                    "ShowMathGraph requires a GUI context".to_string(),
                ));
            }

            let window_name = window_manager.add_new_window("show math graph".to_string());
            pointer.state = InstructionPointerState::ShowMathGraph(window_name, content);
        }
        Instruction::Add(register_address_1, register_address_2, result_register_address) => {
            // @TODO, make this add work on multiple value types
            let left = read_i32_register(value_registers, register_address_1, "Add")?;
            let right = read_i32_register(value_registers, register_address_2, "Add")?;
            let added_result = left.checked_add(right).ok_or_else(|| {
                RuntimeErrorKind::Math("Integer overflow in addition".to_string())
            })?;
            value_registers.insert(*result_register_address, Value::Integer(added_result));
        }
        Instruction::Compare(register_address_1, register_address_2, result_register_address) => {
            let left = read_register(value_registers, register_address_1, "Compare")?;
            let right = read_register(value_registers, register_address_2, "Compare")?;
            let compare_result = left == right;
            value_registers.insert(*result_register_address, Value::Bool(compare_result));
        }
        Instruction::JumpIfTrue(instruction_address, register_address) => {
            if read_bool_register(value_registers, register_address, "JumpIfTrue")? {
                pointer.next_address = *instruction_address;
                return Ok(StepControl::ContinueWithoutIncrement);
            }
        }
        Instruction::ReadFile(output_register_address, value) => {
            let path = value
                .try_as_str()
                .ok_or_else(|| RuntimeErrorKind::TypeMismatch {
                    expected: "text",
                    actual: value.type_string(),
                })?;

            let file_string = std::fs::read_to_string(path).map_err(|error| {
                RuntimeErrorKind::FileIo(format!("Unable to read file '{}': {}", path, error))
            })?;
            value_registers.insert(*output_register_address, Value::Text(file_string));
        }
        Instruction::ReadAsset(output_register_address, asset_id) => {
            let text = program
                .loaded_assets
                .loaded_json
                .get(asset_id)
                .cloned()
                .ok_or_else(|| {
                    RuntimeErrorKind::MissingAsset(format!(
                        "Unable to find JSON asset with id {}",
                        asset_id
                    ))
                })?;
            value_registers.insert(*output_register_address, Value::Text(text));
        }
        Instruction::EvaluateFormula {
            operations,
            inputs,
            output,
        } => {
            let input_values = read_numeric_registers(value_registers, inputs, "EvaluateFormula")?;

            let result =
                evaluate_formula(operations, &input_values).map_err(RuntimeErrorKind::Math)?;
            value_registers.insert(*output, Value::Float(result));
        }
        Instruction::CreateMathFunction {
            name,
            parameter_count,
            operations,
            captured_inputs,
            output,
        } => {
            let captured_values =
                read_numeric_registers(value_registers, captured_inputs, "CreateMathFunction")?;

            let function = MathFunction {
                name: name.clone(),
                parameter_count: *parameter_count,
                operations: operations.clone(),
                captured_values,
            };
            value_registers.insert(*output, Value::MathFunction(function));
        }
    }

    Ok(StepControl::Advance)
}

struct CallerContinuation {
    frame_id: FrameId,
    output_registers: Vec<RegisterAddress>,
}

pub struct GraphFrame {
    id: FrameId,
    graph_id: AssetId,
    value_registers: HashMap<i32, Value>,
    pointers: Vec<InstructionPointer>,
    next_pointer_id: PointerId,
    caller: Option<CallerContinuation>,
    call_depth: usize,
}

impl GraphFrame {
    fn new(
        id: FrameId,
        graph_id: AssetId,
        compiled_graph: Option<&CompiledGraph>,
        caller: Option<CallerContinuation>,
        call_depth: usize,
    ) -> Self {
        let mut value_registers = HashMap::new();
        if let Some(compiled_graph) = compiled_graph {
            for (register_address, value) in &compiled_graph.default_registers {
                value_registers.insert(*register_address, value.clone());
            }
        }

        GraphFrame {
            id,
            graph_id,
            value_registers,
            pointers: vec![InstructionPointer::new(1)],
            next_pointer_id: 2,
            caller,
            call_depth,
        }
    }

    fn spawn_child_pointer(&mut self, start_address: usize, parent_id: PointerId) {
        let pointer_id = self.next_pointer_id;
        self.next_pointer_id += 1;
        self.pointers.push(InstructionPointer::from(
            pointer_id,
            start_address,
            parent_id,
        ));
    }
}

struct InstructionPointer {
    id: PointerId,
    next_address: usize,
    state: InstructionPointerState,

    parent: Option<PointerId>,
    active_children: usize,
}

impl InstructionPointer {
    pub fn new(id: PointerId) -> Self {
        Self {
            id,
            next_address: 0,
            state: InstructionPointerState::Running,

            parent: None,
            active_children: 0,
        }
    }

    pub fn from(id: PointerId, instruction_address: usize, parent: PointerId) -> Self {
        Self {
            id,
            next_address: instruction_address,
            state: InstructionPointerState::Running,

            parent: Some(parent),
            active_children: 0,
        }
    }
}

enum MathGraphContent {
    Points(Vec<[f64; 2]>),
    Function(MathFunction),
}

fn read_register<'a>(
    value_registers: &'a HashMap<i32, Value>,
    register_address: &i32,
    instruction_name: &str,
) -> Result<&'a Value, RuntimeErrorKind> {
    value_registers.get(register_address).ok_or_else(|| {
        RuntimeErrorKind::Internal(format!(
            "Missing register {} in {}",
            register_address, instruction_name
        ))
    })
}

fn read_i32_register(
    value_registers: &HashMap<i32, Value>,
    register_address: &i32,
    instruction_name: &str,
) -> Result<i32, RuntimeErrorKind> {
    let value = read_register(value_registers, register_address, instruction_name)?;
    value
        .try_as_i32()
        .ok_or_else(|| RuntimeErrorKind::TypeMismatch {
            expected: "integer",
            actual: value.type_string(),
        })
}

fn read_f32_register(
    value_registers: &HashMap<i32, Value>,
    register_address: &i32,
    instruction_name: &str,
) -> Result<f32, RuntimeErrorKind> {
    let value = read_register(value_registers, register_address, instruction_name)?;
    value
        .try_as_f32()
        .ok_or_else(|| RuntimeErrorKind::TypeMismatch {
            expected: "float",
            actual: value.type_string(),
        })
}

fn read_bool_register(
    value_registers: &HashMap<i32, Value>,
    register_address: &i32,
    instruction_name: &str,
) -> Result<bool, RuntimeErrorKind> {
    let value = read_register(value_registers, register_address, instruction_name)?;
    value
        .try_as_bool()
        .ok_or_else(|| RuntimeErrorKind::TypeMismatch {
            expected: "bool",
            actual: value.type_string(),
        })
}

fn read_asset_id_register(
    value_registers: &HashMap<i32, Value>,
    register_address: &i32,
    instruction_name: &str,
) -> Result<Option<AssetId>, RuntimeErrorKind> {
    let value = read_register(value_registers, register_address, instruction_name)?;
    value
        .try_as_asset_id()
        .ok_or_else(|| RuntimeErrorKind::TypeMismatch {
            expected: "image",
            actual: value.type_string(),
        })
}

fn read_numeric_registers(
    value_registers: &HashMap<i32, Value>,
    register_addresses: &[i32],
    instruction_name: &str,
) -> Result<Vec<f32>, RuntimeErrorKind> {
    register_addresses
        .iter()
        .map(|register_address| {
            match read_register(value_registers, register_address, instruction_name)? {
                Value::Float(value) => Ok(*value),
                Value::Integer(value) => Ok(*value as f32),
                other => Err(RuntimeErrorKind::TypeMismatch {
                    expected: "float or integer",
                    actual: other.type_string(),
                }),
            }
        })
        .collect()
}

fn sample_math_function(
    function: &MathFunction,
    minimum_x: f64,
    maximum_x: f64,
    sample_count: usize,
) -> Vec<[f64; 2]> {
    if sample_count == 0 {
        return Vec::new();
    }

    let clamped_minimum = minimum_x.clamp(f32::MIN as f64, f32::MAX as f64);
    let clamped_maximum = maximum_x.clamp(f32::MIN as f64, f32::MAX as f64);
    let mut points = Vec::with_capacity(sample_count);
    let mut input_buffer = Vec::with_capacity(1 + function.captured_values.len());
    let mut stack_buffer = Vec::with_capacity(8);

    for step in 0..sample_count {
        let fraction = if sample_count == 1 {
            0.0
        } else {
            step as f64 / (sample_count - 1) as f64
        };
        let x = clamped_minimum + (clamped_maximum - clamped_minimum) * fraction;
        let y =
            match function.evaluate_with_buffers(&[x as f32], &mut input_buffer, &mut stack_buffer)
            {
                Ok(value) => value as f64,
                // Break the plotted curve cleanly across out-of-domain points (e.g. sqrt(-1), 1/0).
                Err(_) => f64::NAN,
            };
        points.push([x, y]);
    }

    points
}

enum InstructionPointerState {
    Running,
    WaitingForFrame(FrameId),
    Sleeping(std::time::Instant),
    ShowImage(String, Option<AssetId>),
    ShowMathGraph(String, MathGraphContent),
}

enum ExecutionAction {
    AddFrame(GraphFrame),
    AddPointer(FrameId, PointerId, InstructionAddress),
    RemovePointer(FrameId, PointerId),
    ReturnOutputs {
        frame_id: FrameId,
        pointer_id: PointerId,
        values: Vec<Value>,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compiler::formula::{ParsedFormula, parse_formula_input};

    fn make_function(expression: &str, captured_values: Vec<f32>) -> MathFunction {
        let ParsedFormula::Function(compiled) = parse_formula_input(expression).unwrap() else {
            panic!("expected function");
        };
        MathFunction {
            name: compiled.name,
            parameter_count: compiled.parameters.len(),
            operations: compiled.operations,
            captured_values,
        }
    }

    #[test]
    fn sample_math_function_evaluates_captured_values_and_domain_gaps() {
        let linear = make_function("f(x) = x * scale + offset", vec![2.0, 1.0]);
        let points = sample_math_function(&linear, 0.0, 4.0, 5);
        assert_eq!(
            points,
            vec![[0.0, 1.0], [1.0, 3.0], [2.0, 5.0], [3.0, 7.0], [4.0, 9.0]]
        );

        let root = make_function("r(x) = sqrt(x)", vec![]);
        let root_points = sample_math_function(&root, -4.0, 4.0, 3);
        assert!(root_points[0][1].is_nan());
        assert_eq!(root_points[1], [0.0, 0.0]);
        assert_eq!(root_points[2], [4.0, 2.0]);
    }

    #[test]
    fn sample_math_function_handles_degenerate_counts_and_extreme_bounds() {
        let identity = make_function("f(x) = x", vec![]);
        assert!(sample_math_function(&identity, -1.0, 1.0, 0).is_empty());
        assert_eq!(
            sample_math_function(&identity, 2.5, 5.0, 1),
            vec![[2.5, 2.5]]
        );

        let extreme = sample_math_function(&identity, -1e308, 1e308, 4);
        assert_eq!(extreme.len(), 4);
        assert!(extreme.iter().all(|[x, _]| x.is_finite()));
    }
}
