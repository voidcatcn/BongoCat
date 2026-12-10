use std::io::Cursor;

use anyhow::{Context, Result, anyhow};
use glam::Vec2;
use inox2d::formats::inp::parse_inp;
use inox2d::model::Model;
use serde_json::Value;

use crate::rig::Rig;

const MAX_MODEL_TEXTURES: usize = 256;

pub struct InpModel {
    pub model: Model,
    pub rig: Rig,
    pub canvas: Vec2,
}

pub fn load_inp(data: &[u8]) -> Result<InpModel> {
    let payload = extract_payload(data)?;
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
    if data.len() < 12 || &data[..8] != b"TRNSRTS\0" {
        return Err(anyhow!("不是有效的 INP 文件"));
    }
    let length = u32::from_be_bytes(data[8..12].try_into()?) as usize;
    let end = 12usize
        .checked_add(length)
        .ok_or_else(|| anyhow!("INP 参数长度溢出"))?;
    let payload = data.get(12..end).ok_or_else(|| anyhow!("INP 参数被截断"))?;
    serde_json::from_slice(payload).context("解析 INP 参数 JSON 失败")
}

#[cfg(test)]
mod tests {
    use super::*;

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
