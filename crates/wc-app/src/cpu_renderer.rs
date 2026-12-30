//! Pure-CPU software rasterizer for `egui::ClippedPrimitive`.
//!
//! Renders `egui` paint output directly into a top-down 32-bit `0x00_RR_GG_BB`
//! framebuffer (native Win32 GDI `BI_RGB` layout) so Lelo Stream can open and
//! operate with zero GPU, zero OpenGL 2+/3+, zero Vulkan, and zero DirectX 12.

use eframe::egui::{
    self,
    epaint::{ImageData, Mesh, Primitive, Vertex},
    ClippedPrimitive, TextureFilter, TextureId, TextureOptions, TextureWrapMode, TexturesDelta,
};
use std::collections::HashMap;

struct CpuTexture {
    width: usize,
    height: usize,
    /// Premultiplied gamma sRGBA pixels `[r, g, b, a]`, row-major top-down.
    pixels: Vec<[u8; 4]>,
    options: TextureOptions,
}

impl CpuTexture {
    fn from_image_data(image: &ImageData, options: TextureOptions) -> Self {
        let [width, height] = image.size();
        let pixels = match image {
            ImageData::Color(color) => color.pixels.iter().map(|c| c.to_array()).collect(),
            ImageData::Font(font) => font.srgba_pixels(None).map(|c| c.to_array()).collect(),
        };
        Self {
            width,
            height,
            pixels,
            options,
        }
    }

    fn patch(&mut self, pos: [usize; 2], image: &ImageData) {
        let [pw, ph] = image.size();
        let src: Vec<[u8; 4]> = match image {
            ImageData::Color(color) => color.pixels.iter().map(|c| c.to_array()).collect(),
            ImageData::Font(font) => font.srgba_pixels(None).map(|c| c.to_array()).collect(),
        };
        for sy in 0..ph {
            let dy = pos[1] + sy;
            if dy >= self.height {
                break;
            }
            for sx in 0..pw {
                let dx = pos[0] + sx;
                if dx >= self.width {
                    break;
                }
                self.pixels[dy * self.width + dx] = src[sy * pw + sx];
            }
        }
    }

    #[inline]
    fn wrap_coord(coord: f32, size: usize, mode: TextureWrapMode) -> f32 {
        match mode {
            TextureWrapMode::ClampToEdge => coord.clamp(0.0, (size - 1) as f32),
            TextureWrapMode::Repeat => {
                let s = size as f32;
                let mut c = coord % s;
                if c < 0.0 {
                    c += s;
                }
                c.min((size - 1) as f32)
            }
            TextureWrapMode::MirroredRepeat => {
                let s = size as f32;
                let period = s * 2.0;
                let mut c = coord % period;
                if c < 0.0 {
                    c += period;
                }
                if c >= s {
                    c = period - c - 1.0;
                }
                c.clamp(0.0, (size - 1) as f32)
            }
        }
    }

    #[inline]
    fn fetch(&self, x: usize, y: usize) -> [u8; 4] {
        self.pixels[y * self.width + x]
    }

    #[inline]
    fn sample(&self, u: f32, v: f32, nearest: bool) -> [f32; 4] {
        if self.width == 0 || self.height == 0 {
            return [1.0, 1.0, 1.0, 1.0];
        }
        let fx = Self::wrap_coord(
            u * self.width as f32 - 0.5,
            self.width,
            self.options.wrap_mode,
        );
        let fy = Self::wrap_coord(
            v * self.height as f32 - 0.5,
            self.height,
            self.options.wrap_mode,
        );

        if nearest || (self.width == 1 && self.height == 1) {
            let ix = (fx.round() as usize).min(self.width - 1);
            let iy = (fy.round() as usize).min(self.height - 1);
            let p = self.fetch(ix, iy);
            return [
                p[0] as f32 * (1.0 / 255.0),
                p[1] as f32 * (1.0 / 255.0),
                p[2] as f32 * (1.0 / 255.0),
                p[3] as f32 * (1.0 / 255.0),
            ];
        }

        let x0 = fx.floor() as usize;
        let y0 = fy.floor() as usize;
        let x1 = (x0 + 1).min(self.width - 1);
        let y1 = (y0 + 1).min(self.height - 1);
        let tx = fx - x0 as f32;
        let ty = fy - y0 as f32;
        let itx = 1.0 - tx;
        let ity = 1.0 - ty;

        let p00 = self.fetch(x0, y0);
        let p10 = self.fetch(x1, y0);
        let p01 = self.fetch(x0, y1);
        let p11 = self.fetch(x1, y1);

        let w00 = itx * ity * (1.0 / 255.0);
        let w10 = tx * ity * (1.0 / 255.0);
        let w01 = itx * ty * (1.0 / 255.0);
        let w11 = tx * ty * (1.0 / 255.0);

        [
            p00[0] as f32 * w00 + p10[0] as f32 * w10 + p01[0] as f32 * w01 + p11[0] as f32 * w11,
            p00[1] as f32 * w00 + p10[1] as f32 * w10 + p01[1] as f32 * w01 + p11[1] as f32 * w11,
            p00[2] as f32 * w00 + p10[2] as f32 * w10 + p01[2] as f32 * w01 + p11[2] as f32 * w11,
            p00[3] as f32 * w00 + p10[3] as f32 * w10 + p01[3] as f32 * w01 + p11[3] as f32 * w11,
        ]
    }
}

pub struct CpuRenderer {
    textures: HashMap<TextureId, CpuTexture>,
    pub width: usize,
    pub height: usize,
    /// Top-down framebuffer packed as `0x00_RR_GG_BB` (Win32 GDI 32-bit `BI_RGB`).
    pub buffer: Vec<u32>,
}

impl Default for CpuRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl CpuRenderer {
    pub fn new() -> Self {
        Self {
            textures: HashMap::new(),
            width: 0,
            height: 0,
            buffer: Vec::new(),
        }
    }

    pub fn apply_textures_delta(&mut self, delta: &TexturesDelta) {
        for (id, image_delta) in &delta.set {
            if let Some(pos) = image_delta.pos {
                if let Some(tex) = self.textures.get_mut(id) {
                    tex.patch(pos, &image_delta.image);
                } else {
                    self.textures.insert(
                        *id,
                        CpuTexture::from_image_data(&image_delta.image, image_delta.options),
                    );
                }
            } else {
                self.textures.insert(
                    *id,
                    CpuTexture::from_image_data(&image_delta.image, image_delta.options),
                );
            }
        }
        for id in &delta.free {
            self.textures.remove(id);
        }
    }

    pub fn paint(
        &mut self,
        width: usize,
        height: usize,
        pixels_per_point: f32,
        clear_color: [u8; 4],
        primitives: &[ClippedPrimitive],
    ) {
        self.width = width;
        self.height = height;
        let pixel_count = width.saturating_mul(height);
        if self.buffer.len() != pixel_count {
            self.buffer.resize(pixel_count, 0);
        }
        if pixel_count == 0 {
            return;
        }
        let clear_packed = pack_rgb(clear_color[0], clear_color[1], clear_color[2]);
        self.buffer.fill(clear_packed);

        for clipped in primitives {
            let clip = clipped.clip_rect;
            let cx0 = (clip.min.x * pixels_per_point).floor().max(0.0) as i32;
            let cy0 = (clip.min.y * pixels_per_point).floor().max(0.0) as i32;
            let cx1 = (clip.max.x * pixels_per_point).ceil().min(width as f32) as i32;
            let cy1 = (clip.max.y * pixels_per_point).ceil().min(height as f32) as i32;
            if cx0 >= cx1 || cy0 >= cy1 {
                continue;
            }
            if let Primitive::Mesh(mesh) = &clipped.primitive {
                self.draw_mesh(mesh, pixels_per_point, [cx0, cy0, cx1, cy1]);
            }
        }
    }

    fn draw_mesh(&mut self, mesh: &Mesh, ppp: f32, clip: [i32; 4]) {
        let Some(texture) = self.textures.get(&mesh.texture_id) else {
            return;
        };
        let verts = &mesh.vertices;
        let indices = &mesh.indices;
        let mut i = 0;

        while i + 2 < indices.len() {
            let i0 = indices[i] as usize;
            let i1 = indices[i + 1] as usize;
            let i2 = indices[i + 2] as usize;

            // Fast path: two triangles forming an axis-aligned rectangle (very common in egui).
            if i + 5 < indices.len() {
                let i3 = indices[i + 3] as usize;
                let i4 = indices[i + 4] as usize;
                let i5 = indices[i + 5] as usize;
                if let (Some(v0), Some(v1), Some(v2), Some(v3), Some(v4), Some(v5)) = (
                    verts.get(i0),
                    verts.get(i1),
                    verts.get(i2),
                    verts.get(i3),
                    verts.get(i4),
                    verts.get(i5),
                ) {
                    if let Some(quad) = match_axis_aligned_quad([v0, v1, v2, v3, v4, v5], ppp) {
                        Self::draw_quad(
                            &mut self.buffer,
                            self.width,
                            texture,
                            quad,
                            clip,
                        );
                        i += 6;
                        continue;
                    }
                }
            }

            if let (Some(v0), Some(v1), Some(v2)) = (verts.get(i0), verts.get(i1), verts.get(i2)) {
                Self::draw_triangle(&mut self.buffer, self.width, texture, v0, v1, v2, ppp, clip);
            }
            i += 3;
        }
    }

    fn draw_quad(
        buffer: &mut [u32],
        buf_w: usize,
        texture: &CpuTexture,
        q: Quad,
        clip: [i32; 4],
    ) {
        let x0 = q.x0.round().max(clip[0] as f32) as i32;
        let y0 = q.y0.round().max(clip[1] as f32) as i32;
        let x1 = q.x1.round().min(clip[2] as f32) as i32;
        let y1 = q.y1.round().min(clip[3] as f32) as i32;
        if x0 >= x1 || y0 >= y1 {
            return;
        }

        // Solid uniform-color rectangle fast path (panels, buttons, borders, backgrounds).
        if q.uniform_color && q.uniform_uv {
            let tc = texture.sample(q.u0, q.v0, true);
            let vc = q.c;
            let sr = vc[0] * tc[0];
            let sg = vc[1] * tc[1];
            let sb = vc[2] * tc[2];
            let sa = vc[3] * tc[3];
            if sa <= 0.0005 {
                return;
            }
            let sr8 = clamp_u8(sr * 255.0);
            let sg8 = clamp_u8(sg * 255.0);
            let sb8 = clamp_u8(sb * 255.0);
            let sa8 = clamp_u8(sa * 255.0);
            if sa8 == 255 {
                let packed = pack_rgb(sr8, sg8, sb8);
                for y in y0..y1 {
                    let row = (y as usize) * buf_w;
                    buffer[row + x0 as usize..row + x1 as usize].fill(packed);
                }
            } else {
                let inv_a = 255 - sa8 as u32;
                for y in y0..y1 {
                    let row = (y as usize) * buf_w;
                    for px in &mut buffer[row + x0 as usize..row + x1 as usize] {
                        *px = blend_over_u8(*px, sr8, sg8, sb8, inv_a);
                    }
                }
            }
            return;
        }

        // Axis-aligned textured quad (video monitors, icons, thumbnails, font glyphs).
        let dw = (q.x1 - q.x0).max(1e-6);
        let dh = (q.y1 - q.y0).max(1e-6);
        let du_dx = (q.u1 - q.u0) / dw;
        let dv_dy = (q.v1 - q.v0) / dh;
        let scale_match = (du_dx.abs() * texture.width as f32 - 1.0).abs() < 0.01
            && (dv_dy.abs() * texture.height as f32 - 1.0).abs() < 0.01;
        let nearest = texture.options.magnification == TextureFilter::Nearest || scale_match;

        let vc = q.c;
        for y in y0..y1 {
            let v = q.v0 + (y as f32 + 0.5 - q.y0) * dv_dy;
            let row = (y as usize) * buf_w;
            for x in x0..x1 {
                let u = q.u0 + (x as f32 + 0.5 - q.x0) * du_dx;
                let tc = texture.sample(u, v, nearest);
                let sa = vc[3] * tc[3];
                if sa <= 0.0005 {
                    continue;
                }
                let sr8 = clamp_u8(vc[0] * tc[0] * 255.0);
                let sg8 = clamp_u8(vc[1] * tc[1] * 255.0);
                let sb8 = clamp_u8(vc[2] * tc[2] * 255.0);
                let sa8 = clamp_u8(sa * 255.0);
                let idx = row + x as usize;
                if sa8 == 255 {
                    buffer[idx] = pack_rgb(sr8, sg8, sb8);
                } else {
                    buffer[idx] = blend_over_u8(buffer[idx], sr8, sg8, sb8, 255 - sa8 as u32);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_triangle(
        buffer: &mut [u32],
        buf_w: usize,
        texture: &CpuTexture,
        v0: &Vertex,
        v1: &Vertex,
        v2: &Vertex,
        ppp: f32,
        clip: [i32; 4],
    ) {
        let p0x = v0.pos.x * ppp;
        let p0y = v0.pos.y * ppp;
        let p1x = v1.pos.x * ppp;
        let p1y = v1.pos.y * ppp;
        let p2x = v2.pos.x * ppp;
        let p2y = v2.pos.y * ppp;

        let area = edge(p0x, p0y, p1x, p1y, p2x, p2y);
        if area.abs() < 1e-6 {
            return;
        }
        let inv_area = 1.0 / area;

        let min_x = p0x.min(p1x).min(p2x).floor().max(clip[0] as f32) as i32;
        let max_x = p0x.max(p1x).max(p2x).ceil().min(clip[2] as f32) as i32;
        let min_y = p0y.min(p1y).min(p2y).floor().max(clip[1] as f32) as i32;
        let max_y = p0y.max(p1y).max(p2y).ceil().min(clip[3] as f32) as i32;
        if min_x >= max_x || min_y >= max_y {
            return;
        }

        let c0 = unpack_color_f32(v0.color);
        let c1 = unpack_color_f32(v1.color);
        let c2 = unpack_color_f32(v2.color);
        let uniform_uv = (v0.uv.x - v1.uv.x).abs() < 1e-6
            && (v0.uv.x - v2.uv.x).abs() < 1e-6
            && (v0.uv.y - v1.uv.y).abs() < 1e-6
            && (v0.uv.y - v2.uv.y).abs() < 1e-6;
        let nearest = texture.options.magnification == TextureFilter::Nearest;
        let const_tc = if uniform_uv {
            Some(texture.sample(v0.uv.x, v0.uv.y, true))
        } else {
            None
        };

        for y in min_y..max_y {
            let py = y as f32 + 0.5;
            let row = (y as usize) * buf_w;
            for x in min_x..max_x {
                let px = x as f32 + 0.5;
                let w0 = edge(p1x, p1y, p2x, p2y, px, py) * inv_area;
                let w1 = edge(p2x, p2y, p0x, p0y, px, py) * inv_area;
                let w2 = 1.0 - w0 - w1;
                if w0 < -1e-5 || w1 < -1e-5 || w2 < -1e-5 {
                    continue;
                }

                let tc = const_tc.unwrap_or_else(|| {
                    let u = w0 * v0.uv.x + w1 * v1.uv.x + w2 * v2.uv.x;
                    let v = w0 * v0.uv.y + w1 * v1.uv.y + w2 * v2.uv.y;
                    texture.sample(u, v, nearest)
                });

                let vr = w0 * c0[0] + w1 * c1[0] + w2 * c2[0];
                let vg = w0 * c0[1] + w1 * c1[1] + w2 * c2[1];
                let vb = w0 * c0[2] + w1 * c1[2] + w2 * c2[2];
                let va = w0 * c0[3] + w1 * c1[3] + w2 * c2[3];

                let sa = va * tc[3];
                if sa <= 0.0005 {
                    continue;
                }
                let sr8 = clamp_u8(vr * tc[0] * 255.0);
                let sg8 = clamp_u8(vg * tc[1] * 255.0);
                let sb8 = clamp_u8(vb * tc[2] * 255.0);
                let sa8 = clamp_u8(sa * 255.0);
                let idx = row + x as usize;
                if sa8 == 255 {
                    buffer[idx] = pack_rgb(sr8, sg8, sb8);
                } else {
                    buffer[idx] = blend_over_u8(buffer[idx], sr8, sg8, sb8, 255 - sa8 as u32);
                }
            }
        }
    }
}

struct Quad {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    u0: f32,
    v0: f32,
    u1: f32,
    v1: f32,
    c: [f32; 4],
    uniform_color: bool,
    uniform_uv: bool,
}

fn match_axis_aligned_quad(verts: [&Vertex; 6], ppp: f32) -> Option<Quad> {
    let first_color = verts[0].color;
    if !verts.iter().all(|v| v.color == first_color) {
        return None;
    }
    let mut x0 = f32::INFINITY;
    let mut y0 = f32::INFINITY;
    let mut x1 = f32::NEG_INFINITY;
    let mut y1 = f32::NEG_INFINITY;
    let mut u0 = f32::INFINITY;
    let mut v0 = f32::INFINITY;
    let mut u1 = f32::NEG_INFINITY;
    let mut v1 = f32::NEG_INFINITY;

    for v in verts {
        let px = v.pos.x * ppp;
        let py = v.pos.y * ppp;
        x0 = x0.min(px);
        y0 = y0.min(py);
        x1 = x1.max(px);
        y1 = y1.max(py);
        u0 = u0.min(v.uv.x);
        v0 = v0.min(v.uv.y);
        u1 = u1.max(v.uv.x);
        v1 = v1.max(v.uv.y);
    }

    // All 6 vertices must sit on the bounding rectangle corners.
    const EPS: f32 = 0.05;
    let mut has_corner = [false; 4];
    for v in verts {
        let px = v.pos.x * ppp;
        let py = v.pos.y * ppp;
        let on_l = (px - x0).abs() < EPS;
        let on_r = (px - x1).abs() < EPS;
        let on_t = (py - y0).abs() < EPS;
        let on_b = (py - y1).abs() < EPS;
        if on_l && on_t {
            has_corner[0] = true;
        } else if on_r && on_t {
            has_corner[1] = true;
        } else if on_l && on_b {
            has_corner[2] = true;
        } else if on_r && on_b {
            has_corner[3] = true;
        } else {
            return None;
        }
    }
    if !has_corner.iter().all(|&b| b) {
        return None;
    }

    let uniform_uv = (u1 - u0).abs() < 1e-6 && (v1 - v0).abs() < 1e-6;
    if !uniform_uv {
        // Verify UVs are axis-aligned (top-left -> u0,v0, bottom-right -> u1,v1).
        for v in verts {
            let px = v.pos.x * ppp;
            let py = v.pos.y * ppp;
            let exp_u = if (px - x0).abs() < EPS { u0 } else { u1 };
            let exp_v = if (py - y0).abs() < EPS { v0 } else { v1 };
            if (v.uv.x - exp_u).abs() > 1e-4 || (v.uv.y - exp_v).abs() > 1e-4 {
                return None;
            }
        }
    }

    Some(Quad {
        x0,
        y0,
        x1,
        y1,
        u0,
        v0,
        u1,
        v1,
        c: unpack_color_f32(first_color),
        uniform_color: true,
        uniform_uv,
    })
}

#[inline]
fn edge(ax: f32, ay: f32, bx: f32, by: f32, px: f32, py: f32) -> f32 {
    (px - ax) * (by - ay) - (py - ay) * (bx - ax)
}

#[inline]
fn unpack_color_f32(c: egui::Color32) -> [f32; 4] {
    let a = c.to_array();
    [
        a[0] as f32 * (1.0 / 255.0),
        a[1] as f32 * (1.0 / 255.0),
        a[2] as f32 * (1.0 / 255.0),
        a[3] as f32 * (1.0 / 255.0),
    ]
}

#[inline]
fn clamp_u8(v: f32) -> u8 {
    v.clamp(0.0, 255.0) as u8
}

#[inline]
fn pack_rgb(r: u8, g: u8, b: u8) -> u32 {
    ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}

/// Premultiplied alpha-over blend in gamma space directly into `0x00_RR_GG_BB`.
#[inline]
fn blend_over_u8(dst: u32, sr: u8, sg: u8, sb: u8, inv_a: u32) -> u32 {
    let dr = (dst >> 16) & 0xFF;
    let dg = (dst >> 8) & 0xFF;
    let db = dst & 0xFF;
    let rr = (sr as u32 + (dr * inv_a + 127) / 255).min(255);
    let rg = (sg as u32 + (dg * inv_a + 127) / 255).min(255);
    let rb = (sb as u32 + (db * inv_a + 127) / 255).min(255);
    (rr << 16) | (rg << 8) | rb
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Color32, ColorImage, Pos2, Rect, Vec2};

    fn white_tex_delta() -> TexturesDelta {
        let mut delta = TexturesDelta::default();
        delta.set.push((
            TextureId::default(),
            egui::epaint::ImageDelta::full(
                ColorImage::new([1, 1], Color32::WHITE),
                TextureOptions::NEAREST,
            ),
        ));
        delta
    }

    #[test]
    fn renders_opaque_rect_and_respects_clip() {
        let mut r = CpuRenderer::new();
        r.apply_textures_delta(&white_tex_delta());

        let mut mesh = Mesh::default();
        mesh.add_colored_rect(
            Rect::from_min_max(Pos2::new(2.0, 2.0), Pos2::new(8.0, 8.0)),
            Color32::from_rgb(200, 100, 50),
        );
        let primitives = vec![ClippedPrimitive {
            clip_rect: Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(5.0, 5.0)),
            primitive: Primitive::Mesh(mesh),
        }];

        r.paint(10, 10, 1.0, [0, 0, 0, 255], &primitives);
        assert_eq!(r.buffer[3 * 10 + 3], pack_rgb(200, 100, 50));
        // Clipped out:
        assert_eq!(r.buffer[6 * 10 + 6], pack_rgb(0, 0, 0));
    }

    #[test]
    fn blends_premultiplied_alpha_over_background() {
        let mut r = CpuRenderer::new();
        r.apply_textures_delta(&white_tex_delta());

        let mut mesh = Mesh::default();
        // Premultiplied 50% red (128, 0, 0, 128) over solid blue (0, 0, 255)
        mesh.add_colored_rect(
            Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(4.0, 4.0)),
            Color32::from_rgba_premultiplied(128, 0, 0, 128),
        );
        let primitives = vec![ClippedPrimitive {
            clip_rect: Rect::from_min_max(Pos2::ZERO, Pos2::new(4.0, 4.0)),
            primitive: Primitive::Mesh(mesh),
        }];

        r.paint(4, 4, 1.0, [0, 0, 255, 255], &primitives);
        let px = r.buffer[0];
        let rr = (px >> 16) & 0xFF;
        let rb = px & 0xFF;
        assert!((126..=130).contains(&rr), "red={rr}");
        assert!((125..=129).contains(&rb), "blue={rb}");
    }

    #[test]
    fn renders_textured_quad_and_partial_patch() {
        let mut r = CpuRenderer::new();
        let id = TextureId::Managed(1);
        let mut delta = TexturesDelta::default();
        delta.set.push((
            id,
            egui::epaint::ImageDelta::full(
                ColorImage::new([2, 2], Color32::BLACK),
                TextureOptions::NEAREST,
            ),
        ));
        r.apply_textures_delta(&delta);

        // Patch top-right pixel to green.
        let mut patch = TexturesDelta::default();
        patch.set.push((
            id,
            egui::epaint::ImageDelta::partial(
                [1, 0],
                ColorImage::new([1, 1], Color32::from_rgb(0, 255, 0)),
                TextureOptions::NEAREST,
            ),
        ));
        r.apply_textures_delta(&patch);

        let mut mesh = Mesh::with_texture(id);
        mesh.add_rect_with_uv(
            Rect::from_min_size(Pos2::ZERO, Vec2::new(2.0, 2.0)),
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        let primitives = vec![ClippedPrimitive {
            clip_rect: Rect::from_min_size(Pos2::ZERO, Vec2::new(2.0, 2.0)),
            primitive: Primitive::Mesh(mesh),
        }];

        r.paint(2, 2, 1.0, [0, 0, 0, 255], &primitives);
        assert_eq!(r.buffer[0], pack_rgb(0, 0, 0));
        assert_eq!(r.buffer[1], pack_rgb(0, 255, 0));
    }
}
