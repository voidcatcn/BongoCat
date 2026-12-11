use std::collections::HashMap;

use anyhow::{Context, Result, anyhow, bail};
use glam::Vec2;
use serde_json::Value;

const MAX_RIG_NODES: usize = 8192;
const MAX_RIG_PARAMETERS: usize = 4096;
const MAX_RIG_BINDINGS: usize = 65_536;
const MAX_RIG_VECTOR_VALUES: usize = 4096;
const MAX_RIG_MATRIX_VALUES: usize = 1_000_000;

#[derive(Clone, Debug)]
pub struct PartMeta {
    pub name: String,
    pub zsort: f32,
    pub vertex_count: usize,
}

#[derive(Debug)]
enum BindingValues {
    Deform(Vec<Vec<Vec<Vec2>>>),
    Opacity(Vec<Vec<f32>>),
    ZSort(Vec<Vec<f32>>),
    Unsupported,
}

#[derive(Debug)]
struct Binding {
    texture_id: usize,
    values: BindingValues,
    nearest: bool,
}

#[derive(Debug)]
struct Parameter {
    name: String,
    min: Vec2,
    max: Vec2,
    default: Vec2,
    axis_x: Vec<f32>,
    axis_y: Vec<f32>,
    bindings: Vec<Binding>,
}

#[derive(Debug, Default)]
pub struct Evaluation {
    pub deform: Vec<Option<Vec<Vec2>>>,
    pub opacity: Vec<Option<f32>>,
    pub z_offset: Vec<f32>,
}

impl Evaluation {
    pub fn deform_for(&self, texture_id: usize) -> Option<&[Vec2]> {
        self.deform.get(texture_id).and_then(Option::as_deref)
    }
}

#[derive(Debug)]
pub struct Rig {
    parameters: Vec<Parameter>,
    parts: Vec<Option<PartMeta>>,
}

impl Rig {
    pub fn from_payload(payload: &Value, texture_count: usize) -> Result<Self> {
        let mut parts = vec![None; texture_count];
        let mut texture_by_node = HashMap::new();
        let mut node_count = 0usize;
        collect_nodes(
            payload
                .get("nodes")
                .ok_or_else(|| anyhow!("INP 缺少 nodes"))?,
            &mut parts,
            &mut texture_by_node,
            &mut node_count,
        )?;

        let mut parameters = Vec::new();
        let mut binding_count = 0usize;
        for value in payload
            .get("param")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let name = value["name"]
                .as_str()
                .ok_or_else(|| anyhow!("参数缺少 name"))?
                .to_owned();
            let min = vec2_from(&value["min"])?;
            let max = vec2_from(&value["max"])?;
            let default = vec2_from(&value["defaults"])?;
            let axis_x = floats(&value["axis_points"][0])?;
            let axis_y = floats(&value["axis_points"][1])?;
            let mut bindings = Vec::new();

            for binding in value
                .get("bindings")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                binding_count = binding_count.saturating_add(1);
                if binding_count > MAX_RIG_BINDINGS {
                    bail!("INP 参数绑定数量超过上限（最大 {MAX_RIG_BINDINGS} 个）");
                }
                let Some(texture_id) = binding
                    .get("node")
                    .and_then(Value::as_u64)
                    .and_then(|node| texture_by_node.get(&(node as u32)).copied())
                else {
                    continue;
                };
                let nearest = binding
                    .get("interpolate_mode")
                    .and_then(Value::as_str)
                    .is_some_and(|mode| mode == "Nearest");
                let kind = binding
                    .get("param_name")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let values = match kind {
                    "deform" => BindingValues::Deform(vec2_matrix(&binding["values"])?),
                    "opacity" => BindingValues::Opacity(float_matrix(&binding["values"])?),
                    "zSort" => BindingValues::ZSort(float_matrix(&binding["values"])?),
                    _ => BindingValues::Unsupported,
                };
                bindings.push(Binding {
                    texture_id,
                    values,
                    nearest,
                });
            }

            if parameters.len() >= MAX_RIG_PARAMETERS {
                bail!("INP 参数数量超过上限（最大 {MAX_RIG_PARAMETERS} 个）");
            }
            parameters.push(Parameter {
                name,
                min,
                max,
                default,
                axis_x,
                axis_y,
                bindings,
            });
        }

        Ok(Self { parameters, parts })
    }

    pub fn part(&self, texture_id: usize) -> Option<&PartMeta> {
        self.parts.get(texture_id).and_then(Option::as_ref)
    }

    pub fn evaluate(&self, overrides: &HashMap<&'static str, Vec2>) -> Evaluation {
        let mut evaluation = Evaluation {
            deform: vec![None; self.parts.len()],
            opacity: vec![None; self.parts.len()],
            z_offset: vec![0.0; self.parts.len()],
        };
        for parameter in &self.parameters {
            let value = overrides
                .get(parameter.name.as_str())
                .copied()
                .unwrap_or(parameter.default)
                .clamp(parameter.min, parameter.max);
            let norm = normalized(value, parameter.min, parameter.max);
            let x = bracket(&parameter.axis_x, norm.x);
            let y = bracket(&parameter.axis_y, norm.y);

            for binding in &parameter.bindings {
                let sampler = Sampler {
                    x_a: x.0,
                    x_b: x.1,
                    x_t: x.2,
                    y_a: y.0,
                    y_b: y.1,
                    y_t: y.2,
                    nearest: binding.nearest,
                };
                match &binding.values {
                    BindingValues::Deform(matrix) => {
                        let part = self.part(binding.texture_id);
                        let Some(part) = part else { continue };
                        let offsets = evaluation.deform[binding.texture_id]
                            .get_or_insert_with(|| vec![Vec2::ZERO; part.vertex_count]);
                        sampler.add_vec2_matrix(matrix, offsets);
                    }
                    BindingValues::Opacity(matrix) => {
                        evaluation.opacity[binding.texture_id] = Some(sampler.scalar(matrix, 1.0));
                    }
                    BindingValues::ZSort(matrix) => {
                        evaluation.z_offset[binding.texture_id] += sampler.scalar(matrix, 0.0);
                    }
                    BindingValues::Unsupported => {}
                }
            }
        }
        evaluation
    }
}

fn collect_nodes(
    node: &Value,
    parts: &mut [Option<PartMeta>],
    texture_by_node: &mut HashMap<u32, usize>,
    node_count: &mut usize,
) -> Result<()> {
    *node_count = node_count.saturating_add(1);
    if *node_count > MAX_RIG_NODES {
        bail!("INP 节点数量超过上限（最大 {MAX_RIG_NODES} 个）");
    }
    let uuid = node.get("uuid").and_then(Value::as_u64).unwrap_or_default() as u32;
    if node.get("type").and_then(Value::as_str) == Some("Part")
        && let Some(texture_id) = node
            .get("textures")
            .and_then(Value::as_array)
            .and_then(|items| items.first())
            .and_then(Value::as_u64)
            .map(|value| value as usize)
        && let Some(slot) = parts.get_mut(texture_id)
    {
        let vertex_count = node["mesh"]["verts"]
            .as_array()
            .map_or(0, |vertices| vertices.len() / 2);
        *slot = Some(PartMeta {
            name: node["name"].as_str().unwrap_or_default().to_owned(),
            zsort: node["zsort"].as_f64().unwrap_or_default() as f32,
            vertex_count,
        });
        texture_by_node.insert(uuid, texture_id);
    }
    for child in node
        .get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        collect_nodes(child, parts, texture_by_node, node_count)?;
    }
    Ok(())
}

fn normalized(value: Vec2, min: Vec2, max: Vec2) -> Vec2 {
    let x = if max.x == min.x {
        0.0
    } else {
        (value.x - min.x) / (max.x - min.x)
    };
    let y = if max.y == min.y {
        0.0
    } else {
        (value.y - min.y) / (max.y - min.y)
    };
    Vec2::new(x.clamp(0.0, 1.0), y.clamp(0.0, 1.0))
}

fn bracket(points: &[f32], value: f32) -> (usize, usize, f32) {
    if points.len() <= 1 {
        return (0, 0, 0.0);
    }
    match points.binary_search_by(|point| point.total_cmp(&value)) {
        Ok(0) => (0, 1, 0.0),
        Ok(index) if index >= points.len() - 1 => (points.len() - 2, points.len() - 1, 1.0),
        Ok(index) => (index, index + 1, 0.0),
        Err(0) => (0, 1, 0.0),
        Err(index) if index >= points.len() => (points.len() - 2, points.len() - 1, 1.0),
        Err(index) => {
            let begin = points[index - 1];
            let end = points[index];
            (
                index - 1,
                index,
                ((value - begin) / (end - begin)).clamp(0.0, 1.0),
            )
        }
    }
}

#[derive(Clone, Copy)]
struct Sampler {
    x_a: usize,
    x_b: usize,
    x_t: f32,
    y_a: usize,
    y_b: usize,
    y_t: f32,
    nearest: bool,
}

impl Sampler {
    fn scalar(self, matrix: &[Vec<f32>], fallback: f32) -> f32 {
        // MINT/Inochi 0.8 writes the value grid as [x][y]. Inox2D's
        // transposed matrix indexing exposes the same order here.
        let value = |x: usize, y: usize| {
            matrix
                .get(x)
                .and_then(|column| column.get(y))
                .copied()
                .unwrap_or(fallback)
        };
        let x_a = if self.nearest && self.x_t >= 0.5 {
            self.x_b
        } else {
            self.x_a
        };
        let y_a = if self.nearest && self.y_t >= 0.5 {
            self.y_b
        } else {
            self.y_a
        };
        if self.nearest {
            return value(x_a, y_a);
        }
        let top = lerp(
            value(self.x_a, self.y_a),
            value(self.x_b, self.y_a),
            self.x_t,
        );
        let bottom = lerp(
            value(self.x_a, self.y_b),
            value(self.x_b, self.y_b),
            self.x_t,
        );
        lerp(top, bottom, self.y_t)
    }

    fn add_vec2_matrix(self, matrix: &[Vec<Vec<Vec2>>], out: &mut [Vec2]) {
        let cell = |x: usize, y: usize| {
            matrix
                .get(x)
                .and_then(|column| column.get(y))
                .map(Vec::as_slice)
                .unwrap_or(&[])
        };
        let top_a = cell(self.x_a, self.y_a);
        let top_b = cell(self.x_b, self.y_a);
        let bottom_a = cell(self.x_a, self.y_b);
        let bottom_b = cell(self.x_b, self.y_b);
        for (index, target) in out.iter_mut().enumerate() {
            let value = if self.nearest {
                let x = if self.x_t >= 0.5 { top_b } else { top_a };
                let source = if self.y_t >= 0.5 {
                    if self.x_t >= 0.5 { bottom_b } else { bottom_a }
                } else {
                    x
                };
                source.get(index).copied().unwrap_or(Vec2::ZERO)
            } else {
                let top = lerp2(
                    top_a.get(index).copied().unwrap_or(Vec2::ZERO),
                    top_b.get(index).copied().unwrap_or(Vec2::ZERO),
                    self.x_t,
                );
                let bottom = lerp2(
                    bottom_a.get(index).copied().unwrap_or(Vec2::ZERO),
                    bottom_b.get(index).copied().unwrap_or(Vec2::ZERO),
                    self.x_t,
                );
                lerp2(top, bottom, self.y_t)
            };
            *target += value;
        }
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn lerp2(a: Vec2, b: Vec2, t: f32) -> Vec2 {
    a + (b - a) * t
}

fn vec2_from(value: &Value) -> Result<Vec2> {
    let values = floats(value)?;
    if values.len() != 2 {
        return Err(anyhow!("期望二维向量"));
    }
    Ok(Vec2::new(values[0], values[1]))
}

fn floats(value: &Value) -> Result<Vec<f32>> {
    let values = value
        .as_array()
        .ok_or_else(|| anyhow!("期望数字数组"))
        .context("解析 Inox2D 参数")?;
    if values.len() > MAX_RIG_VECTOR_VALUES {
        bail!("INP 参数向量长度超过上限（最大 {MAX_RIG_VECTOR_VALUES} 个值）");
    }
    values
        .iter()
        .map(|value| {
            value
                .as_f64()
                .map(|value| value as f32)
                .ok_or_else(|| anyhow!("期望数字"))
        })
        .collect()
}

fn float_matrix(value: &Value) -> Result<Vec<Vec<f32>>> {
    let rows = value.as_array().ok_or_else(|| anyhow!("期望数字矩阵"))?;
    let mut total = 0usize;
    let mut matrix = Vec::with_capacity(rows.len());
    for row in rows {
        let values = floats(row)?;
        total = total.saturating_add(values.len());
        if total > MAX_RIG_MATRIX_VALUES {
            bail!("INP 参数矩阵数据量超过上限（最大 {MAX_RIG_MATRIX_VALUES} 个值）");
        }
        matrix.push(values);
    }
    Ok(matrix)
}

fn vec2_matrix(value: &Value) -> Result<Vec<Vec<Vec<Vec2>>>> {
    let rows = value.as_array().ok_or_else(|| anyhow!("期望变形矩阵"))?;
    let mut total = 0usize;
    let mut matrix = Vec::with_capacity(rows.len());
    for row in rows {
        let cells = row
            .as_array()
            .ok_or_else(|| anyhow!("变形矩阵行不是数组"))?;
        let mut out_row = Vec::with_capacity(cells.len());
        for cell in cells {
            let values = cell.as_array().ok_or_else(|| anyhow!("变形单元不是数组"))?;
            total = total.saturating_add(values.len());
            if total > MAX_RIG_MATRIX_VALUES {
                bail!("INP 变形矩阵数据量超过上限（最大 {MAX_RIG_MATRIX_VALUES} 个值）");
            }
            out_row.push(values.iter().map(vec2_from).collect::<Result<Vec<_>>>()?);
        }
        matrix.push(out_row);
    }
    Ok(matrix)
}
