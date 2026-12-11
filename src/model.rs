use std::io::Cursor;

use anyhow::{Context, Result, anyhow, bail};
use glam::Vec2;
use inox2d::formats::inp::parse_inp;
use inox2d::model::Model;
use serde_json::Value;

use crate::rig::Rig;
use crate::safe_io::MAX_MODEL_BYTES;

const MAX_MODEL_TEXTURES: usize = 256;
const MAX_INP_PAYLOAD_BYTES: usize = 16 * 1024 * 1024;
const MAX_MODEL_NODES: usize = 8192;
const MAX_MODEL_VERTICES: usize = 2_000_000;
const MAX_MODEL_INDICES: usize = 6_000_000;
const MAX_MODEL_PARAMETERS: usize = 4096;
const MAX_MODEL_BINDINGS: usize = 65_536;
const MAX_MODEL_PARAMETER_VALUES: usize = 4_000_000;
const MAX_MODEL_VENDORS: usize = 64;
const MAX_VENDOR_NAME_BYTES: usize = 1024;
const MAX_VENDOR_PAYLOAD_BYTES: usize = 2 * 1024 * 1024;

pub struct InpModel {
    pub model: Model,
    pub rig: Rig,
    pub canvas: Vec2,
}

pub fn load_inp(data: &[u8]) -> Result<InpModel> {
    let payload_end = inp_payload_end(data)?;
    let payload = extract_payload(data)?;
    validate_payload(&payload)?;
    validate_binary_sections(data, payload_end)?;
    let mut model = parse_inp(Cursor::new(data)).context("解析 Inox2D 模型失败")?;
    if model.textures.len() > MAX_MODEL_TEXTURES {
        return Err(anyhow!(
            "模型纹理数量超过上限（最大 {MAX_MODEL_TEXTURES} 个）"
        ));
    }
    let rig = Rig::from_payload(&payload, model.textures.len()).context("建立模型参数绑定失败")?;
    let canvas = payload
        .get("meta")
        .and_then(|meta| meta.get("bongoCanvas"))
        .and_then(|canvas| canvas.as_array())
        .and_then(|canvas| {
            Some(Vec2::new(
                canvas.first()?.as_f64()? as f32,
                canvas.get(1)?.as_f64()? as f32,
            ))
        })
        .filter(|canvas| {
            canvas.is_finite()
                && (1.0..=16_384.0).contains(&canvas.x)
                && (1.0..=16_384.0).contains(&canvas.y)
        })
        .unwrap_or_else(|| Vec2::new(612.0, 354.0));
    model.puppet.init_transforms();
    model.puppet.init_rendering();
    model.puppet.init_params();
    Ok(InpModel { model, rig, canvas })
}

pub fn extract_payload(data: &[u8]) -> Result<Value> {
    let end = inp_payload_end(data)?;
    serde_json::from_slice(&data[12..end]).context("解析 INP 参数 JSON 失败")
}

fn inp_payload_end(data: &[u8]) -> Result<usize> {
    if data.len() < 12 || &data[..8] != b"TRNSRTS\0" {
        return Err(anyhow!("不是有效的 INP 文件"));
    }
    let length = u32::from_be_bytes(data[8..12].try_into()?) as usize;
    if length > MAX_INP_PAYLOAD_BYTES {
        bail!(
            "INP 参数长度超过上限（最大 {} MiB）",
            MAX_INP_PAYLOAD_BYTES / 1024 / 1024
        );
    }
    let end = 12usize
        .checked_add(length)
        .ok_or_else(|| anyhow!("INP 参数长度溢出"))?;
    if end > data.len() {
        bail!("INP 参数被截断");
    }
    Ok(end)
}

fn read_section_u32(data: &[u8], cursor: &mut usize, label: &str) -> Result<usize> {
    let end = cursor
        .checked_add(4)
        .ok_or_else(|| anyhow!("{label}长度溢出"))?;
    let bytes = data
        .get(*cursor..end)
        .ok_or_else(|| anyhow!("{label}被截断"))?;
    *cursor = end;
    Ok(u32::from_be_bytes(bytes.try_into()?) as usize)
}

fn skip_section_bytes(data: &[u8], cursor: &mut usize, length: usize, label: &str) -> Result<()> {
    let end = cursor
        .checked_add(length)
        .ok_or_else(|| anyhow!("{label}长度溢出"))?;
    if end > data.len() {
        bail!("{label}被截断");
    }
    *cursor = end;
    Ok(())
}

fn validate_binary_sections(data: &[u8], payload_end: usize) -> Result<()> {
    let texture_header_end = payload_end
        .checked_add(8)
        .ok_or_else(|| anyhow!("INP 纹理段长度溢出"))?;
    if data.get(payload_end..texture_header_end) != Some(b"TEX_SECT") {
        bail!("INP 缺少有效纹理段");
    }
    let mut cursor = texture_header_end;
    let texture_count = read_section_u32(data, &mut cursor, "INP 纹理数量")?;
    if texture_count > MAX_MODEL_TEXTURES {
        bail!("模型纹理数量超过上限（最大 {MAX_MODEL_TEXTURES} 个）");
    }
    for _ in 0..texture_count {
        let texture_length = read_section_u32(data, &mut cursor, "INP 纹理长度")?;
        if texture_length > MAX_MODEL_BYTES as usize {
            bail!("INP 单个纹理超过大小上限（最大 128 MiB）");
        }
        let encoding = *data
            .get(cursor)
            .ok_or_else(|| anyhow!("INP 纹理编码被截断"))?;
        cursor += 1;
        if encoding > 1 {
            bail!("INP 包含不支持的纹理编码：{encoding}");
        }
        skip_section_bytes(data, &mut cursor, texture_length, "INP 纹理数据")?;
    }

    let extension_header_end = cursor.saturating_add(8);
    if data.len() >= extension_header_end && &data[cursor..extension_header_end] == b"EXT_SECT" {
        cursor = extension_header_end;
        let vendor_count = read_section_u32(data, &mut cursor, "INP 扩展数量")?;
        if vendor_count > MAX_MODEL_VENDORS {
            bail!("INP 扩展数据数量超过上限（最大 {MAX_MODEL_VENDORS} 个）");
        }
        for _ in 0..vendor_count {
            let name_length = read_section_u32(data, &mut cursor, "INP 扩展名称长度")?;
            if name_length > MAX_VENDOR_NAME_BYTES {
                bail!("INP 扩展名称超过大小上限");
            }
            skip_section_bytes(data, &mut cursor, name_length, "INP 扩展名称")?;
            let payload_length = read_section_u32(data, &mut cursor, "INP 扩展数据长度")?;
            if payload_length > MAX_VENDOR_PAYLOAD_BYTES {
                bail!("INP 扩展数据超过大小上限");
            }
            skip_section_bytes(data, &mut cursor, payload_length, "INP 扩展数据")?;
        }
    }
    Ok(())
}

fn validate_payload(payload: &Value) -> Result<()> {
    let root = payload
        .get("nodes")
        .ok_or_else(|| anyhow!("INP 缺少节点树"))?;
    let mut stack = vec![root];
    let mut node_count = 0usize;
    let mut vertex_values = 0usize;
    let mut index_values = 0usize;

    while let Some(node) = stack.pop() {
        node_count = node_count.saturating_add(1);
        if node_count > MAX_MODEL_NODES {
            bail!("INP 节点数量超过上限（最大 {MAX_MODEL_NODES} 个）");
        }
        if let Some(mesh) = node.get("mesh") {
            if let Some(vertices) = mesh.get("verts").and_then(Value::as_array) {
                vertex_values = vertex_values.saturating_add(vertices.len() / 2);
            }
            if let Some(indices) = mesh.get("indices").and_then(Value::as_array) {
                index_values = index_values.saturating_add(indices.len());
            }
            if vertex_values > MAX_MODEL_VERTICES {
                bail!("INP 网格顶点数量超过上限（最大 {MAX_MODEL_VERTICES} 个）");
            }
            if index_values > MAX_MODEL_INDICES {
                bail!("INP 网格索引数量超过上限（最大 {MAX_MODEL_INDICES} 个）");
            }
        }
        if let Some(children) = node.get("children").and_then(Value::as_array) {
            if stack.len().saturating_add(children.len()) > MAX_MODEL_NODES {
                bail!("INP 节点数量超过上限（最大 {MAX_MODEL_NODES} 个）");
            }
            stack.extend(children.iter());
        }
    }

    let parameters = payload
        .get("param")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    if parameters.len() > MAX_MODEL_PARAMETERS {
        bail!("INP 参数数量超过上限（最大 {MAX_MODEL_PARAMETERS} 个）");
    }
    let mut binding_count = 0usize;
    let mut parameter_values = 0usize;
    for parameter in parameters {
        parameter_values = parameter_values.saturating_add(
            parameter
                .get("axis_points")
                .and_then(Value::as_array)
                .map_or(0, |axes| {
                    axes.iter().filter_map(Value::as_array).map(Vec::len).sum()
                }),
        );
        if let Some(bindings) = parameter.get("bindings").and_then(Value::as_array) {
            binding_count = binding_count.saturating_add(bindings.len());
            if binding_count > MAX_MODEL_BINDINGS {
                bail!("INP 参数绑定数量超过上限（最大 {MAX_MODEL_BINDINGS} 个）");
            }
        }
        if parameter_values > MAX_MODEL_PARAMETER_VALUES {
            bail!("INP 参数数据量超过上限（最大 {MAX_MODEL_PARAMETER_VALUES} 个值）");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn malformed_inp_inputs_do_not_panic() {
        use serde_json::json;
        use std::panic::catch_unwind;

        let fuzz_payload = json!({
            "nodes": {"children": [{"mesh": {"verts": [1, 2], "indices": [0, 1, 999]}}]},
            "param": [{"name": "x", "min": [0, 0], "max": [1, 1], "defaults": [0, 0],
                "axis_points": [[0], [1]], "bindings": []}]
        });
        let fuzz_json = serde_json::to_vec(&fuzz_payload).unwrap();
        let mut fuzz_data = Vec::with_capacity(12 + fuzz_json.len());
        fuzz_data.extend_from_slice(b"TRNSRTS\0");
        fuzz_data.extend_from_slice(&(fuzz_json.len() as u32).to_be_bytes());
        fuzz_data.extend_from_slice(&fuzz_json);
        let cases = vec![
            Vec::new(),
            b"TRNSRTS\0\0\0\0".to_vec(),
            b"TRNSRTS\0\0\0\0\x04null".to_vec(),
            b"TRNSRTS\0\0\0\0\x02{}".to_vec(),
            fuzz_data,
        ];

        for (index, data) in cases.into_iter().enumerate() {
            let result = catch_unwind(|| load_inp(&data));
            assert!(result.is_ok(), "malformed INP case {index} panicked");
            assert!(
                result.unwrap().is_err(),
                "malformed INP case {index} was accepted"
            );
        }
    }

    fn minimal_inp_with_sections(sections: &[u8]) -> Vec<u8> {
        let payload = br#"{"nodes":{}}"#;
        let mut data = b"TRNSRTS\0".to_vec();
        data.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        data.extend_from_slice(payload);
        data.extend_from_slice(sections);
        data
    }

    #[test]
    fn oversized_texture_and_vendor_counts_are_rejected_before_parser_allocation() {
        let mut huge_textures = b"TEX_SECT".to_vec();
        huge_textures.extend_from_slice(&u32::MAX.to_be_bytes());
        assert!(load_inp(&minimal_inp_with_sections(&huge_textures)).is_err());

        let mut huge_vendors = b"TEX_SECT".to_vec();
        huge_vendors.extend_from_slice(&0u32.to_be_bytes());
        huge_vendors.extend_from_slice(b"EXT_SECT");
        huge_vendors.extend_from_slice(&u32::MAX.to_be_bytes());
        assert!(load_inp(&minimal_inp_with_sections(&huge_vendors)).is_err());
    }

    #[test]
    fn truncated_texture_sections_are_rejected() {
        let mut sections = b"TEX_SECT".to_vec();
        sections.extend_from_slice(&1u32.to_be_bytes());
        sections.extend_from_slice(&8u32.to_be_bytes());
        sections.push(0);
        sections.extend_from_slice(&[1, 2, 3]);
        assert!(load_inp(&minimal_inp_with_sections(&sections)).is_err());
    }

    #[test]
    fn oversized_payload_length_is_rejected() {
        let mut data = b"TRNSRTS\0".to_vec();
        data.extend_from_slice(&((MAX_INP_PAYLOAD_BYTES + 1) as u32).to_be_bytes());
        assert!(extract_payload(&data).is_err());
    }

    #[test]
    fn excessive_model_complexity_is_rejected() {
        use serde_json::json;

        let children = (0..=MAX_MODEL_NODES).map(|_| json!({})).collect::<Vec<_>>();
        let payload = json!({"nodes": {"children": children}});
        assert!(validate_payload(&payload).is_err());
    }

    #[test]
    fn all_original_models_parse() {
        for data in [
            include_bytes!("../assets/models/standard.inp").as_slice(),
            include_bytes!("../assets/models/keyboard.inp").as_slice(),
            include_bytes!("../assets/models/gamepad.inp").as_slice(),
        ] {
            let loaded = load_inp(data).expect("embedded original model should parse");
            assert!(loaded.model.textures.len() > 10);
            assert!(loaded.rig.part(0).is_some());
        }
    }
}
