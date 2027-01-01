// Copyright (c) 2026 Torviello.
//! How many kinds of answer an ONNX file says it gives: the last size of its
//! output. Only that is read, field by field, so a large file never comes into
//! memory, and nothing in the file is taken for granted.

use std::io::{Read, Seek, SeekFrom};

/// Protobuf field numbers of `onnx.proto`.
const MODEL_GRAPH: u64 = 7;
const GRAPH_OUTPUT: u64 = 12;
const VALUE_NAME: u64 = 1;
const VALUE_TYPE: u64 = 2;
const TYPE_TENSOR: u64 = 1;
const TENSOR_SHAPE: u64 = 2;
const SHAPE_DIM: u64 = 1;
const DIM_VALUE: u64 = 1;

/// More fields than any graph has; a file of nothing but tiny fields ends here.
const MOST_FIELDS: u32 = 2_000_000;
const NAME_LIMIT: u64 = 1024;

/// One output of the graph: its name and, per size, the number if it is fixed.
#[derive(Debug, PartialEq, Eq)]
pub struct Output {
    pub name: String,
    pub shape: Vec<Option<u64>>,
}

/// A part of the file that holds fields.
#[derive(Clone, Copy)]
struct Span {
    at: u64,
    end: u64,
}

enum Field {
    Number(u64),
    Part(Span),
    Other,
}

struct Reader<T> {
    file: T,
    fields: u32,
}

impl<T: Read + Seek> Reader<T> {
    fn byte(&mut self, span: &mut Span) -> Option<u8> {
        if span.at >= span.end {
            return None;
        }
        let mut one = [0];
        self.file.seek(SeekFrom::Start(span.at)).ok()?;
        self.file.read_exact(&mut one).ok()?;
        span.at += 1;
        Some(one[0])
    }

    fn varint(&mut self, span: &mut Span) -> Option<u64> {
        let mut value = 0;
        for shift in (0..64).step_by(7) {
            let byte = self.byte(span)?;
            value |= u64::from(byte & 0x7f) << shift;
            if byte < 0x80 {
                return Some(value);
            }
        }
        None
    }

    /// The next field of `span`; `None` at its end and at anything malformed.
    fn next(&mut self, span: &mut Span) -> Option<(u64, Field)> {
        self.fields = self.fields.checked_sub(1)?;
        let key = self.varint(span)?;
        let field = match key & 7 {
            0 => Field::Number(self.varint(span)?),
            kind @ (1 | 5) => {
                span.at = span.at.checked_add(if kind == 1 { 8 } else { 4 })?;
                Field::Other
            }
            2 => {
                let length = self.varint(span)?;
                let at = span.at;
                let end = at.checked_add(length).filter(|end| *end <= span.end)?;
                span.at = end;
                Field::Part(Span { at, end })
            }
            _ => return None,
        };
        Some((key >> 3, field))
    }

    /// The parts of `span` that are field `number`.
    fn parts(&mut self, mut span: Span, number: u64) -> Vec<Span> {
        let mut found = Vec::new();
        while let Some((this, field)) = self.next(&mut span) {
            if let Field::Part(part) = field
                && this == number
                && found.len() < 64
            {
                found.push(part);
            }
        }
        found
    }

    fn part(&mut self, span: Span, number: u64) -> Option<Span> {
        self.parts(span, number).first().copied()
    }

    fn dimension(&mut self, mut span: Span) -> Option<u64> {
        while let Some((number, field)) = self.next(&mut span) {
            if let Field::Number(value) = field
                && number == DIM_VALUE
            {
                return Some(value);
            }
        }
        None
    }

    fn name(&mut self, value: Span) -> Option<String> {
        let part = self.part(value, VALUE_NAME)?;
        let length = (part.end - part.at).min(NAME_LIMIT);
        let mut bytes = vec![0; usize::try_from(length).ok()?];
        self.file.seek(SeekFrom::Start(part.at)).ok()?;
        self.file.read_exact(&mut bytes).ok()?;
        String::from_utf8(bytes).ok()
    }

    fn output(&mut self, value: Span) -> Option<Output> {
        let name = self.name(value)?;
        let kind = self.part(value, VALUE_TYPE)?;
        let tensor = self.part(kind, TYPE_TENSOR)?;
        let shape = self.part(tensor, TENSOR_SHAPE)?;
        let sizes = self.parts(shape, SHAPE_DIM);
        let shape = sizes.into_iter().map(|size| self.dimension(size)).collect();
        Some(Output { name, shape })
    }
}

/// The outputs of the graph, as far as the file can be read.
pub fn outputs(mut file: impl Read + Seek) -> Vec<Output> {
    let Ok(end) = file.seek(SeekFrom::End(0)) else {
        return Vec::new();
    };
    let mut reader = Reader {
        file,
        fields: MOST_FIELDS,
    };
    let Some(graph) = reader.part(Span { at: 0, end }, MODEL_GRAPH) else {
        return Vec::new();
    };
    let found = reader.parts(graph, GRAPH_OUTPUT);
    found
        .into_iter()
        .filter_map(|value| reader.output(value))
        .collect()
}

/// The kinds of answer of a classifier (`[batch, kinds]`), of a detector with
/// boxes and scores apart (`logits`), or of one that answers in rows of
/// `4 + 1 + kinds`. `None` when the file leaves it open.
#[must_use]
pub fn answers(outputs: &[Output], detection: bool, detr: bool) -> Option<u64> {
    let output = if detr {
        outputs.iter().find(|output| output.name == "logits")?
    } else {
        outputs.first()?
    };
    let shape = output.shape.as_slice();
    let last = match (detection, detr, shape) {
        (false, _, [_, last]) | (true, true, [_, _, last]) => (*last)?,
        (true, false, [_, _, width]) => (*width)?.checked_sub(5)?,
        _ => return None,
    };
    (last > 0).then_some(last)
}
