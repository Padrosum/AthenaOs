#[allow(unused_imports)]
use std::prelude::*;
use crate::ast::{ClassDecl, Ty};
use std::collections::HashMap;

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct Layout {
    pub name: String,
    pub size: u32,
    pub is_union: bool,
    pub fields: Vec<FieldLayout>,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct FieldLayout {
    pub name: String,
    pub offset: u32,
    pub size: u32,
    pub stride: u32,
    pub signed: bool,
    pub ty: Ty,
}

#[derive(Clone, Copy, Debug)]
pub struct Overlay {
    pub width: u8,
    pub signed: bool,
}

pub fn align_up(n: u32, align: u32) -> u32 {
    if align == 0 {
        return n;
    }
    n.saturating_add(align - 1) & !(align - 1)
}

pub fn overlay(name: &str) -> Option<Overlay> {
    match name {
        "i8" | "I8" => Some(Overlay {
            width: 1,
            signed: true,
        }),
        "u8" | "U8" => Some(Overlay {
            width: 1,
            signed: false,
        }),
        "i16" | "I16" => Some(Overlay {
            width: 2,
            signed: true,
        }),
        "u16" | "U16" => Some(Overlay {
            width: 2,
            signed: false,
        }),
        "i32" | "I32" => Some(Overlay {
            width: 4,
            signed: true,
        }),
        "u32" | "U32" => Some(Overlay {
            width: 4,
            signed: false,
        }),
        "i64" | "I64" => Some(Overlay {
            width: 8,
            signed: true,
        }),
        "u64" | "U64" => Some(Overlay {
            width: 8,
            signed: false,
        }),
        _ => None,
    }
}

impl Overlay {
    pub fn ty(self) -> Ty {
        match (self.width, self.signed) {
            (1, true) => Ty::I8,
            (1, false) => Ty::U8,
            (2, true) => Ty::I16,
            (2, false) => Ty::U16,
            (4, true) => Ty::I32,
            (4, false) => Ty::U32,
            (8, false) => Ty::U64,
            _ => Ty::I64,
        }
    }
}

/// Whether loads through this type sign-extend. For a pointer or an array that
/// is about the element, since the slot's flag ends up in the pointer.
pub fn ty_signed(ty: &Ty) -> bool {
    if let Ty::Ptr(elem) | Ty::Array(elem, _) = ty {
        return !matches!(**elem, Ty::Ptr(_)) && ty_signed(elem);
    }
    matches!(
        ty,
        Ty::I8 | Ty::I16 | Ty::I32 | Ty::I64 | Ty::Bool | Ty::F64
    )
}

pub fn ty_stride(ty: &Ty, layouts: &HashMap<String, Layout>) -> u32 {
    match ty {
        Ty::Array(elem, _) => ty_size(elem, layouts).max(1),
        Ty::Ptr(elem) => ty_size(elem, layouts).max(1),
        other => ty_size(other, layouts).max(1),
    }
}

pub fn ty_align(ty: &Ty, layouts: &HashMap<String, Layout>) -> u32 {
    match ty {
        Ty::U0 => 1,
        Ty::I8 | Ty::U8 | Ty::Bool => 1,
        Ty::I16 | Ty::U16 => 2,
        Ty::I32 | Ty::U32 => 4,
        Ty::I64 | Ty::U64 | Ty::F64 | Ty::Ptr(_) => 8,
        Ty::Array(elem, _) => ty_align(elem, layouts),
        Ty::Class(name) => layouts.get(name).map(|l| l.size.clamp(1, 8)).unwrap_or(8),
    }
}

pub fn ty_size(ty: &Ty, layouts: &HashMap<String, Layout>) -> u32 {
    match ty {
        Ty::U0 => 0,
        Ty::I8 | Ty::U8 | Ty::Bool => 1,
        Ty::I16 | Ty::U16 => 2,
        Ty::I32 | Ty::U32 => 4,
        Ty::I64 | Ty::U64 | Ty::F64 | Ty::Ptr(_) => 8,
        Ty::Array(elem, Some(n)) => ty_size(elem, layouts).saturating_mul(u32::try_from(*n).unwrap_or(u32::MAX)),
        Ty::Array(_, None) => 8,
        Ty::Class(name) => layouts.get(name).map(|l| l.size).unwrap_or(8),
    }
}

pub fn layout_from_decl(decl: &ClassDecl, layouts: &HashMap<String, Layout>) -> Layout {
    let mut fields = Vec::new();
    let mut off: u32 = 0;
    let mut size: u32 = 0;
    let mut max_align: u32 = 1;
    for f in &decl.fields {
        let fsize = ty_size(&f.ty, layouts);
        let falign = ty_align(&f.ty, layouts).max(1);
        max_align = max_align.max(falign);
        let stride = ty_stride(&f.ty, layouts);
        let offset = if decl.is_union {
            0
        } else {
            off = align_up(off, falign);
            off
        };
        fields.push(FieldLayout {
            name: f.name.clone(),
            offset,
            size: fsize,
            stride,
            signed: ty_signed(&f.ty),
            ty: f.ty.clone(),
        });
        if decl.is_union {
            size = size.max(fsize);
        } else {
            off = off.saturating_add(fsize);
            size = off;
        }
    }
    if !decl.is_union {
        size = align_up(size, max_align.max(1));
    }
    Layout {
        name: decl.name.clone(),
        size,
        is_union: decl.is_union,
        fields,
    }
}

pub fn find_field<'a>(layout: &'a Layout, name: &str) -> Option<&'a FieldLayout> {
    layout.fields.iter().find(|f| f.name == name)
}
