use egui_plot::{Legend, Line, Plot, PlotPoints};
use std::{collections::HashMap, path::PathBuf, str::FromStr};

use crate::{
    assets::AssetId,
    compiler::{
        Instruction, Program,
        formula::{MathFunction, evaluate_formula},
    },
    value::Value,
};

mod executor_settings;
pub use executor_settings::ExecutorSettings;

mod executor_output;
pub use executor_output::ExecuteUnit;
pub use executor_output::ExecutorOutput;

mod window_manager;
use window_manager::WindowManager;

type FrameIndex = usize;
type PointerIndex = usize;

type InstructionAddress = usize;

pub struct Executor {
    program: Program,
    pub settings: ExecutorSettings,
    window_manager: WindowManager,

    frames: Vec<GraphFrame>,
}

impl Executor {
    pub fn new(program: Program, settings: ExecutorSettings) -> Self {
        let initial_frame = GraphFrame::new(program.entry_graph_id);

        Self {
            program,

            settings,
            window_manager: WindowManager::new(),

            frames: vec![initial_frame],
        }
    }

    pub fn is_running(&self) -> bool {
        !self.frames.is_empty()
    }

    pub fn run(&mut self, ui: Option<&mut egui::Ui>) -> ExecutorOutput {
        let mut execution_output = ExecutorOutput::new(); // @TODO, sice of instructions can be preallocated to the number of pointers

        if self.frames.is_empty() {
            return execution_output;
        }

        let mut execution_actions = Vec::new();

        for (frame_index, frame) in self.frames.iter_mut().enumerate() {
            let graph = self.program.compiled_graphs.get(&frame.graph_id).unwrap();

            let time_now = std::time::Instant::now();

            for (pointer_index, pointer) in frame.pointers.iter_mut().enumerate() {
                match &pointer.state // @TODO, consider moving this state bahavior into the instructions
                {
                    InstructionPointerState::Running => {},
                    InstructionPointerState::Sleeping(time_wake) =>
                    {
                        if time_now < *time_wake
                        {
                            execution_output.execute_units.push( ExecuteUnit {
                                                                        graph_id: frame.graph_id,
                                                                        instruction_address: pointer.next_address - 1
                                                                        }
                                                                    ); // @TODo, look into if this can be done in another way
                            continue;
                        }

                        pointer.state = InstructionPointerState::Running;
                    },
                    InstructionPointerState::ShowImage( window_name, image_asset_id ) =>
                    {
                        let mut window_got_closed = false;
                        ui.as_ref().unwrap().show_viewport_immediate(
                            egui::ViewportId::from_hash_of(window_name.clone()),
                            egui::ViewportBuilder::default()
                            .with_title(window_name)
                            .with_inner_size([600.0, 400.0]),
                            |ui, _class| {

                                window_got_closed = ui.input(|i| i.viewport().close_requested());

                                if image_asset_id.is_none()
                                {

                                }
                                else
                                {
                                    let image = self.program.loaded_assets.loaded_images.get(&image_asset_id.unwrap()).expect("image asset id is not in loaded_assets");

                                    let image_texture = ui.load_texture("image", image.clone(), Default::default());
                                    ui.image(&image_texture);
                                }
                            },
                        );

                        if !window_got_closed
                        {
                            continue;
                        }

                        self.window_manager.remove_window(window_name);
                        pointer.state = InstructionPointerState::Running;
                    },
                    InstructionPointerState::ShowMathGraph( window_name, content ) =>
                    {
                        let mut window_got_closed = false;
                        ui.as_ref().unwrap().show_viewport_immediate(
                            egui::ViewportId::from_hash_of(window_name.clone()),
                            egui::ViewportBuilder::default()
                            .with_title(window_name)
                            .with_inner_size([600.0, 400.0]),
                            |ui, _class| {

                                window_got_closed = ui.input(|i| i.viewport().close_requested());

                                let plot = match content {
                                    MathGraphContent::Points(_) => {
                                        Plot::new("My Plot").legend(Legend::default())
                                    }
                                    MathGraphContent::Function(_) => Plot::new("My Plot")
                                        .legend(Legend::default())
                                        .default_x_bounds(-10.0, 10.0)
                                        .default_y_bounds(-10.0, 10.0),
                                };

                                plot.show(ui, |plot_ui| match content {
                                    MathGraphContent::Points(points) => {
                                        plot_ui.line(Line::new(
                                            "Graph",
                                            PlotPoints::from(points.clone()),
                                        ));
                                    }
                                    MathGraphContent::Function(function) => {
                                        let bounds = plot_ui.plot_bounds();
                                        let (min_x, max_x) = if bounds.is_valid_x() {
                                            (*bounds.range_x().start(), *bounds.range_x().end())
                                        } else {
                                            (-10.0, 10.0)
                                        };
                                        let samples = sample_math_function(function, min_x, max_x, 512);
                                        plot_ui.line(Line::new(
                                            function.name.clone(),
                                            PlotPoints::from(samples),
                                        ));
                                    }
                                });
                            },
                        );

                        if !window_got_closed
                        {
                            continue;
                        }

                        self.window_manager.remove_window(window_name);
                        pointer.state = InstructionPointerState::Running;
                    }
                }

                let next_instruction = &graph.instructions.get(pointer.next_address).unwrap();

                match next_instruction {
                    Instruction::SetConst(register_address, value) => {
                        frame
                            .value_registers
                            .insert(*register_address, value.clone());
                    }
                    Instruction::Copy(from_register_address, to_register_address) => {
                        frame.value_registers.insert(
                            *to_register_address,
                            frame
                                .value_registers
                                .get(from_register_address)
                                .unwrap()
                                .clone(),
                        );
                    }
                    Instruction::CreateList(
                        list_element_register_addresses,
                        to_register_address,
                    ) => {
                        let mut elements =
                            Vec::with_capacity(list_element_register_addresses.len());

                        for register_address in list_element_register_addresses {
                            elements
                                .push(frame.value_registers.get(register_address).unwrap().clone());
                        }

                        frame
                            .value_registers
                            .insert(*to_register_address, Value::List(elements));
                    }
                    Instruction::Jump(instruction_address) => {
                        pointer.next_address = *instruction_address;
                        continue; // To skip the pointer increment in the end
                    }
                    Instruction::Print(register_address) => {
                        let text = frame
                            .value_registers
                            .get(register_address)
                            .unwrap()
                            .to_string();
                        println!("{}", text);

                        execution_output.outputs.push(text);
                    }
                    Instruction::Return => {
                        execution_actions
                            .push(ExecutionAction::RemovePointer(frame_index, pointer_index));
                    }
                    Instruction::JumpIfFalse(instruction_address, register_address) => {
                        if !frame
                            .value_registers
                            .get(register_address)
                            .unwrap()
                            .as_bool()
                        {
                            pointer.next_address = *instruction_address;
                            continue; // To skip the pointer increment in the end
                        }
                    }
                    Instruction::Wait(register_address) => {
                        pointer.state = InstructionPointerState::Sleeping(
                            std::time::Instant::now()
                                + std::time::Duration::from_secs_f32(
                                    frame
                                        .value_registers
                                        .get(register_address)
                                        .unwrap()
                                        .as_f32(),
                                ),
                        );
                    }
                    Instruction::CallGraph(node_graph_id) => {
                        execution_actions.push(ExecutionAction::AddFrame(*node_graph_id));
                    }
                    Instruction::ShowImage(register_address) => {
                        let image_asset_id = frame
                            .value_registers
                            .get(register_address)
                            .unwrap()
                            .as_asset_id();

                        let window_name =
                            self.window_manager.add_new_window("show image".to_string());
                        pointer.state =
                            InstructionPointerState::ShowImage(window_name, image_asset_id);
                    }
                    Instruction::Fork(instruction_address) => {
                        execution_actions.push(ExecutionAction::AddPointer(
                            frame_index,
                            pointer_index,
                            *instruction_address,
                        ));
                    }
                    Instruction::Join => {
                        if pointer.active_children > 0 {
                            continue;
                        }
                    }
                    Instruction::ShowMathGraph(register_address) => {
                        let content = match frame.value_registers.get(register_address).unwrap() {
                            Value::List(list) => {
                                let mut points = Vec::with_capacity(list.len());
                                for point_value in list {
                                    match point_value {
                                        Value::Point2d(x, y) => points.push([*x as f64, *y as f64]),
                                        _ => {
                                            panic!("tried to read invalid value in show math graph")
                                        }
                                    }
                                }
                                MathGraphContent::Points(points)
                            }
                            Value::MathFunction(function) => {
                                if function.parameter_count != 1 {
                                    panic!(
                                        "ShowMathGraph only supports single-variable functions, got '{}' with {} parameters",
                                        function.name, function.parameter_count
                                    );
                                }
                                MathGraphContent::Function(function.clone())
                            }
                            other => panic!(
                                "unsupported value type '{}' in show math graph",
                                other.type_string()
                            ),
                        };

                        let window_name = self
                            .window_manager
                            .add_new_window("show math graph".to_string());
                        pointer.state =
                            InstructionPointerState::ShowMathGraph(window_name, content);
                    }
                    Instruction::Add(
                        register_address_1,
                        register_address_2,
                        result_register_address,
                    ) => {
                        // @TODO, make this add work on multiple value types
                        let added_result = frame.value_registers[register_address_1].as_i32()
                            + frame.value_registers[register_address_2].as_i32();
                        frame
                            .value_registers
                            .insert(*result_register_address, Value::Integer(added_result));
                    }
                    Instruction::Compare(
                        register_address_1,
                        register_address_2,
                        result_register_address,
                    ) => {
                        let compare_result = frame.value_registers[register_address_1]
                            == frame.value_registers[register_address_2];
                        frame
                            .value_registers
                            .insert(*result_register_address, Value::Bool(compare_result));
                    }
                    Instruction::JumpIfTrue(instruction_address, register_address) => {
                        if frame
                            .value_registers
                            .get(register_address)
                            .unwrap()
                            .as_bool()
                        {
                            pointer.next_address = *instruction_address;
                            continue; // To skip the pointer increment in the end
                        }
                    }
                    Instruction::ReadFile(output_register_address, value) => {
                        let path_string = value.as_string();
                        let path = PathBuf::from_str(&path_string).unwrap(); // This might be bad

                        let file_string = std::fs::read_to_string(&path)
                            .unwrap_or(format!("Unable to read file {}", path.display()));
                        frame
                            .value_registers
                            .insert(*output_register_address, Value::Text(file_string));
                    }
                    Instruction::ReadAsset(output_register_address, asset_id) => {
                        let text = self
                            .program
                            .loaded_assets
                            .loaded_json
                            .get(asset_id)
                            .cloned()
                            .unwrap_or_else(|| {
                                format!("unable to find JSON asset with id {}", asset_id)
                            });
                        frame
                            .value_registers
                            .insert(*output_register_address, Value::Text(text));
                    }
                    Instruction::EvaluateFormula {
                        operations,
                        inputs,
                        output,
                    } => {
                        let input_values: Vec<f32> = inputs
                            .iter()
                            .map(|register_address| {
                                match frame
                                    .value_registers
                                    .get(register_address)
                                    .expect("missing input register when evaluating formula")
                                {
                                    Value::Float(value) => *value,
                                    Value::Integer(value) => *value as f32,
                                    other => panic!(
                                        "unsupported value type '{}' in EvaluateFormula",
                                        other.type_string()
                                    ),
                                }
                            })
                            .collect();

                        let result = evaluate_formula(operations, &input_values)
                            .expect("runtime error while evaluating formula");
                        frame.value_registers.insert(*output, Value::Float(result));
                    }
                    Instruction::CreateMathFunction {
                        name,
                        parameter_count,
                        operations,
                        captured_inputs,
                        output,
                    } => {
                        let captured_values: Vec<f32> = captured_inputs
                            .iter()
                            .map(|register_address| {
                                match frame.value_registers.get(register_address).expect(
                                    "missing captured input register when creating math function",
                                ) {
                                    Value::Float(value) => *value,
                                    Value::Integer(value) => *value as f32,
                                    other => panic!(
                                        "unsupported value type '{}' in CreateMathFunction",
                                        other.type_string()
                                    ),
                                }
                            })
                            .collect();

                        let function = MathFunction {
                            name: name.clone(),
                            parameter_count: *parameter_count,
                            operations: operations.clone(),
                            captured_values,
                        };
                        frame
                            .value_registers
                            .insert(*output, Value::MathFunction(function));
                    }
                }

                if let Some(artificial_delay) = self.settings.artificial_delay {
                    match pointer.state {
                        InstructionPointerState::Sleeping(instant) => {
                            pointer.state =
                                InstructionPointerState::Sleeping(instant + artificial_delay);
                        }
                        _ => {
                            pointer.state = InstructionPointerState::Sleeping(
                                std::time::Instant::now() + artificial_delay,
                            );
                        }
                    }
                }

                execution_output.execute_units.push(ExecuteUnit {
                    graph_id: frame.graph_id,
                    instruction_address: pointer.next_address,
                });
                pointer.next_address += 1;
            }
        }

        for action in execution_actions {
            match action {
                ExecutionAction::AddFrame(node_graph_asset_id) => {
                    self.frames.push(GraphFrame::new(node_graph_asset_id));
                }
                // ExecutionAction::RemoveFrame( frame_index ) =>
                // {
                //     self.frames.remove( frame_index );
                // },
                ExecutionAction::AddPointer(
                    frame_index,
                    parent_pointer_index,
                    start_instruction_address,
                ) => {
                    self.frames[frame_index].pointers[parent_pointer_index].active_children += 1;
                    self.frames[frame_index]
                        .pointers
                        .push(InstructionPointer::from(
                            start_instruction_address,
                            parent_pointer_index,
                        )); // This is potentially slightly dangerous in the future, as it might access a frame that has been removed
                }
                ExecutionAction::RemovePointer(frame_index, pointer_index) => {
                    let frame = self.frames.get_mut(frame_index).unwrap();

                    let removed_pointer = frame.pointers.remove(pointer_index);

                    if let Some(parent) = removed_pointer.parent {
                        frame.pointers.get_mut(parent).unwrap().active_children -= 1;
                    }

                    if self.frames[frame_index].pointers.is_empty() {
                        self.frames.remove(frame_index);
                    }
                }
            }
        }

        execution_output
    }
}

pub struct GraphFrame {
    graph_id: AssetId,
    value_registers: HashMap<i32, Value>,
    pointers: Vec<InstructionPointer>,
}

impl GraphFrame {
    pub fn new(graph_id: AssetId) -> Self {
        GraphFrame {
            graph_id,
            value_registers: HashMap::new(),
            pointers: vec![InstructionPointer::new()],
        }
    }
}

struct InstructionPointer {
    next_address: usize,
    state: InstructionPointerState,

    parent: Option<usize>,
    active_children: usize,
}

impl InstructionPointer {
    pub fn new() -> Self {
        Self {
            next_address: 0,
            state: InstructionPointerState::Running,

            parent: None,
            active_children: 0,
        }
    }

    pub fn from(instruction_address: usize, parent: usize) -> Self {
        Self {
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

fn sample_math_function(
    function: &MathFunction,
    minimum_x: f64,
    maximum_x: f64,
    sample_count: usize,
) -> Vec<[f64; 2]> {
    let mut points = Vec::with_capacity(sample_count);
    let mut input_buffer = Vec::with_capacity(1 + function.captured_values.len());
    let span = maximum_x - minimum_x;

    for step in 0..sample_count {
        let fraction = step as f64 / (sample_count.saturating_sub(1).max(1)) as f64;
        let x = minimum_x + span * fraction;
        let y = match function.evaluate_with_buffer(&[x as f32], &mut input_buffer) {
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
    Sleeping(std::time::Instant),
    ShowImage(String, Option<AssetId>),
    ShowMathGraph(String, MathGraphContent),
}

enum ExecutionAction {
    AddFrame(AssetId),
    // RemoveFrame( FrameIndex ), // @TODO, add this back with a "stop" node
    AddPointer(FrameIndex, PointerIndex, InstructionAddress),
    RemovePointer(FrameIndex, PointerIndex),
}
