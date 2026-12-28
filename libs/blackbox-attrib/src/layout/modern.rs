//! The modern AttribSys layout of 2006, 32-bit keys and pointers. Measured on NFS: Carbon's (PC) `attributes.bin`
//! (`docs/formats/attributes.md`, "Modern layout"). Most records keep the legacy offsets; what differs is the export
//! entry (16 bytes, no reserved word), the class header's counts and the 8-byte `StringKey` without a 64-bit hash.

use super::{
    ArrayLayout, BlobLayout, ClassLoadLayout, CollectionLoadLayout, DatabaseLoadLayout, DefinitionLayout, EntryLayout,
    ExportLayout, Layout, RefSpecLayout, StringKeyLayout,
};

pub const MODERN: Layout = Layout {
    name: "modern",
    used_by: "NFS: Carbon (2006)",
    export: ExportLayout { len: 16, id: 0x00, kind: 0x04, reserved: None, size: 0x08, offset: 0x0C },
    class_load: ClassLoadLayout {
        len: 0x20,
        key: 0x00,
        collection_reserve: 0x04,
        definition_count: 0x08,
        definitions: 0x0C,
        // 0x10, 0x14: the static data and its size, 0 in every class of the reference install.
        layout_size: 0x18,
        // 0x1C: a u16 that is 0 in every class; the count is the u16 after it.
        layout_count: 0x1E,
    },
    definition: DefinitionLayout {
        len: 0x10,
        key: 0x00,
        type_key: 0x04,
        offset: 0x08,
        size: 0x0A,
        max_count: 0x0C,
        flags: 0x0E,
        alignment_log2: 0x0F,
    },
    collection_load: CollectionLoadLayout {
        header_len: 0x20,
        key: 0x00,
        class: 0x04,
        parent: 0x08,
        table_reserve: 0x0C,
        entry_count: 0x14,
        type_count: 0x18,
        // The type list is padded to this many entries before the entries start.
        types_len: Some(0x1A),
        layout: 0x1C,
    },
    // 0x0A: node flags; 0x40 marks a value stored in the entry.
    entry: EntryLayout { len: 0x0C, key: 0x00, data: 0x04, type_index: 0x08, node_flags: 0x0A },
    database_load: DatabaseLoadLayout { header_len: 0x10, type_count: 0x08, type_names: 0x0C },
    array: ArrayLayout { header_len: 8, capacity: 0, count: 2, item_size: 4, flags: 6, aligned16: 0x8000 },
    string_key: StringKeyLayout { len: 8, hash64: None, hash32: 0x00, string: 0x04 },
    ref_spec: RefSpecLayout { len: 12, class: 0x00, collection: 0x04 },
    blob: BlobLayout { len: 8, size: 0x00, data: 0x04 },
    inline_max: 4,
    pointer_len: 4,
};
