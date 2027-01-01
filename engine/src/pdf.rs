// SPDX-License-Identifier: MPL-2.0
//! Yerleşmiş sayfaları PDF olarak yazar.
use crate::{font::Fonts, layout::*, model::*, picture::Pictures};
use miniz_oxide::deflate::compress_to_vec_zlib;
use pdf_writer::{types::*, Content, Filter, Finish, Name, Pdf, Rect, Ref, Str, TextStr};

pub fn write(title: &str, sheets: &[Sheet], fonts: &mut Fonts, pictures: &Pictures) -> Result<Vec<u8>, String> {
    let mut pdf = Pdf::new();
    let mut next = 0;
    let mut id = || { next += 1; Ref::new(next) };
    let (catalog, tree, info) = (id(), id(), id());
    let font_ids: Vec<Ref> = fonts.list.iter().map(|_| id()).collect();
    let image_ids: Vec<Ref> = pictures.list.iter().map(|_| id()).collect();
    let page_ids: Vec<Ref> = sheets.iter().map(|_| id()).collect();
    pdf.catalog(catalog).pages(tree);
    pdf.pages(tree).kids(page_ids.iter().copied()).count(sheets.len() as i32);
    pdf.document_info(info).title(TextStr(title)).producer(TextStr("Quavent"));

    for (sheet, page_id) in sheets.iter().zip(&page_ids) {
        let content_id = id();
        let height = sheet.size[1];
        let mut c = Content::new();
        for op in &sheet.ops { draw(&mut c, op, height, fonts); }
        pdf.stream(content_id, &compress_to_vec_zlib(&c.finish(), 6)).filter(Filter::FlateDecode);
        let mut page = pdf.page(*page_id);
        page.parent(tree).media_box(Rect::new(0.0, 0.0, pt(sheet.size[0]), pt(height))).contents(content_id);
        let mut res = page.resources();
        let mut f = res.fonts();
        for (i, r) in font_ids.iter().enumerate() { f.pair(Name(format!("F{i}").as_bytes()), *r); }
        f.finish();
        let mut x = res.x_objects();
        for (i, r) in image_ids.iter().enumerate() { x.pair(Name(format!("I{i}").as_bytes()), *r); }
    }

    for (font, font_id) in fonts.list.iter().zip(&font_ids) {
        let (cid, descriptor, file, cmap) = (id(), id(), id(), id());
        let base = format!("QVNTAA+{}", font.name);
        let system = SystemInfo { registry: Str(b"Adobe"), ordering: Str(b"Identity"), supplement: 0 };
        pdf.type0_font(*font_id).base_font(Name(base.as_bytes())).encoding_predefined(Name(b"Identity-H")).descendant_font(cid).to_unicode(cmap);
        let mut d = pdf.cid_font(cid);
        d.subtype(CidFontType::Type2).base_font(Name(base.as_bytes())).system_info(system).font_descriptor(descriptor).cid_to_gid_map_predefined(Name(b"Identity"));
        let mut widths = d.widths();
        for (gid, (_, advance)) in &font.unicode { widths.consecutive(*gid, [(*advance * 1000.0) as f32]); }
        widths.finish();
        d.finish();
        let face = ttf_parser::Face::parse(&font.data, font.index).map_err(|e| e.to_string())?;
        let k = 1000.0 / font.units as f32;
        let b = face.global_bounding_box();
        pdf.font_descriptor(descriptor).name(Name(base.as_bytes())).flags(FontFlags::SYMBOLIC)
            .bbox(Rect::new(b.x_min as f32 * k, b.y_min as f32 * k, b.x_max as f32 * k, b.y_max as f32 * k))
            .italic_angle(face.italic_angle()).ascent(font.ascent as f32 * 1000.0).descent(font.descent as f32 * 1000.0)
            .cap_height(face.capital_height().unwrap_or(face.ascender()) as f32 * k).stem_v(80.0).font_file2(file);
        let subset = subsetter::subset(&font.data, font.index, &font.used).map_err(|e| format!("{}: {e}", font.name))?;
        let packed = compress_to_vec_zlib(&subset, 6);
        let mut s = pdf.stream(file, &packed);
        s.filter(Filter::FlateDecode);
        s.finish();
        let mut map = UnicodeCmap::new(Name(b"Quavent"), SystemInfo { registry: Str(b"Adobe"), ordering: Str(b"UCS"), supplement: 0 });
        for (gid, (ch, _)) in &font.unicode { map.pair(*gid, *ch); }
        pdf.cmap(cmap, &map.finish());
    }

    for (p, image_id) in pictures.list.iter().zip(&image_ids) {
        let mask = p.mask.as_ref().map(|m| (id(), m));
        let mut x = pdf.image_xobject(*image_id, &p.data);
        x.filter(if p.jpeg { Filter::DctDecode } else { Filter::FlateDecode });
        x.width(p.width as i32).height(p.height as i32).bits_per_component(8);
        if p.gray { x.color_space().device_gray() } else { x.color_space().device_rgb() };
        if let Some((m, _)) = mask { x.s_mask(m); }
        x.finish();
        if let Some((m, data)) = mask {
            let mut x = pdf.image_xobject(m, data);
            x.filter(Filter::FlateDecode);
            x.width(p.width as i32).height(p.height as i32).bits_per_component(8);
            x.color_space().device_gray();
        }
    }
    Ok(pdf.finish())
}

fn pt(mm: f64) -> f32 { (mm * PT) as f32 }

fn draw(c: &mut Content, op: &Op, page: f64, fonts: &mut Fonts) {
    c.save_state();
    if let Op::Text { clip: Some(r), .. } | Op::Image { clip: Some(r), .. } = op {
        c.rect(pt(r[0]), pt(page - r[1] - r[3]), pt(r[2]), pt(r[3])).clip_nonzero().end_path();
    }
    match op {
        Op::Text { font, size, x, baseline, text, color: [r, g, b], .. } => {
            let bytes = fonts.list[*font].encode(text);
            c.set_fill_rgb(*r, *g, *b).begin_text().set_font(Name(format!("F{font}").as_bytes()), *size as f32)
                .next_line(pt(*x), pt(page - baseline)).show(Str(&bytes)).end_text();
        }
        Op::Line { from, to, width, color: [r, g, b] } => {
            c.set_stroke_rgb(*r, *g, *b).set_line_width(pt(*width)).set_line_cap(LineCapStyle::ProjectingSquareCap)
                .move_to(pt(from[0]), pt(page - from[1])).line_to(pt(to[0]), pt(page - to[1])).stroke();
        }
        Op::Image { picture, rect: [x, y, w, h], .. } => {
            c.transform([pt(*w), 0.0, 0.0, pt(*h), pt(*x), pt(page - y - h)]).x_object(Name(format!("I{picture}").as_bytes()));
        }
        Op::Bars { rects, color: [r, g, b] } => {
            c.set_fill_rgb(*r, *g, *b);
            for [x, y, w, h] in rects { c.rect(pt(*x), pt(page - y - h), pt(*w), pt(*h)); }
            c.fill_nonzero();
        }
        Op::Shape { kind, rect: [x, y, w, h], width, color: [r, g, b] } => {
            c.set_stroke_rgb(*r, *g, *b).set_line_width(pt(*width));
            let (x, y, w, h) = (pt(*x), pt(page - y - h), pt(*w), pt(*h));
            if *kind == ShapeKind::Rectangle { c.rect(x, y, w, h); } else {
                let (rx, ry) = (w / 2.0, h / 2.0);
                let (cx, cy, kx, ky) = (x + rx, y + ry, rx * 0.5523, ry * 0.5523);
                c.move_to(cx + rx, cy)
                    .cubic_to(cx + rx, cy + ky, cx + kx, cy + ry, cx, cy + ry).cubic_to(cx - kx, cy + ry, cx - rx, cy + ky, cx - rx, cy)
                    .cubic_to(cx - rx, cy - ky, cx - kx, cy - ry, cx, cy - ry).cubic_to(cx + kx, cy - ry, cx + rx, cy - ky, cx + rx, cy).close_path();
            }
            c.stroke();
        }
    }
    c.restore_state();
}
