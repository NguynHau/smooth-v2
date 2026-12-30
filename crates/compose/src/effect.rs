//! Minimal effect graph nodes for `CompositionEffectFactory`: the compositor only needs to be
//! told which Direct2D effect it is and what its properties are.
use windows::core::*;
use windows::Foundation::{IPropertyValue, PropertyValue};
use windows::Graphics::Effects::{IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectSource_Impl, IGraphicsEffect_Impl};
use windows::Win32::Foundation::E_INVALIDARG;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::System::WinRT::Graphics::Direct2D::*;

pub enum Value {
    F32(f32),
    U32(u32),
    Bool(bool),
    Floats(Vec<f32>),
}

#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
pub struct Effect {
    id: GUID,
    values: Vec<Value>,
    source: IGraphicsEffectSource,
}

impl Effect {
    pub fn saturation(source: IGraphicsEffectSource, amount: f32) -> IGraphicsEffect {
        Effect { id: CLSID_D2D1Saturation, values: vec![Value::F32(amount)], source }.into()
    }
    pub fn blur(source: IGraphicsEffectSource, sigma: f32) -> IGraphicsEffect {
        // Deviation, optimisation (balanced), border (hard: no transparent edge creeping in).
        Effect { id: CLSID_D2D1GaussianBlur, values: vec![Value::F32(sigma), Value::U32(1), Value::U32(1)], source }.into()
    }
    /// One colour, the denser the brighter the source is: `slope * brightness + offset`.
    pub fn veil(source: IGraphicsEffectSource, (r, g, b): (f32, f32, f32), slope: f32, offset: f32) -> IGraphicsEffect {
        // What red, green, blue and alpha of the source add to each channel, and what is added in any case.
        let mut matrix = vec![0.0; 20];
        for (row, weight) in [0.2126, 0.7152, 0.0722].into_iter().enumerate() {
            matrix[row * 4 + 3] = weight * slope;
        }
        matrix[16..].copy_from_slice(&[r, g, b, offset]);
        // Premultiplied, and nothing beyond 0 and 1.
        Effect { id: CLSID_D2D1ColorMatrix, values: vec![Value::Floats(matrix), Value::U32(1), Value::Bool(true)], source }.into()
    }
    /// Every channel becomes `amplitude * value ^ exponent + offset`; what is see-through stays so.
    pub fn curve(source: IGraphicsEffectSource, (amplitude, exponent, offset): (f32, f32, f32)) -> IGraphicsEffect {
        let mut values = vec![];
        for alpha in [false, false, false, true] {
            values.extend([Value::F32(amplitude), Value::F32(exponent), Value::F32(offset), Value::Bool(alpha)]);
        }
        values.push(Value::Bool(true));
        Effect { id: CLSID_D2D1GammaTransfer, values, source }.into()
    }
}

impl IGraphicsEffect_Impl for Effect_Impl {
    fn Name(&self) -> Result<HSTRING> {
        Ok(HSTRING::new())
    }
    fn SetName(&self, _: &HSTRING) -> Result<()> {
        Ok(())
    }
}
impl IGraphicsEffectSource_Impl for Effect_Impl {}
impl IGraphicsEffectD2D1Interop_Impl for Effect_Impl {
    fn GetEffectId(&self) -> Result<GUID> {
        Ok(self.id)
    }
    fn GetNamedPropertyMapping(&self, _: &PCWSTR, _: *mut u32, _: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING) -> Result<()> {
        Err(E_INVALIDARG.into())
    }
    fn GetPropertyCount(&self) -> Result<u32> {
        Ok(self.values.len() as u32)
    }
    fn GetProperty(&self, i: u32) -> Result<IPropertyValue> {
        match self.values.get(i as usize) {
            Some(Value::F32(v)) => PropertyValue::CreateSingle(*v)?.cast(),
            Some(Value::U32(v)) => PropertyValue::CreateUInt32(*v)?.cast(),
            Some(Value::Floats(v)) => PropertyValue::CreateSingleArray(v)?.cast(),
            Some(Value::Bool(v)) => PropertyValue::CreateBoolean(*v)?.cast(),
            None => Err(E_INVALIDARG.into()),
        }
    }
    fn GetSource(&self, _: u32) -> Result<IGraphicsEffectSource> {
        Ok(self.source.clone())
    }
    fn GetSourceCount(&self) -> Result<u32> {
        Ok(1)
    }
}
