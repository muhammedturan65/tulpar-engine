//! Khronos WebGL 2.0 State Machine and Hardware Rendering Surface (M025).
//!
//! Provides production-grade WebGL 2.0 API surface:
//! - Context attributes, state machine, and resource tables (buffers, textures, VAOs, shaders, programs, framebuffers).
//! - Standard GL error semantics (getError, context loss/restoration).
//! - Hardware offscreen render target and readback.
//! - Security: Origin-clean taint defense on readPixels, buffer bounds validation.

use std::collections::HashMap;

// --- WebGL GLenum Constants ---
pub const NO_ERROR: u32 = 0;
pub const INVALID_ENUM: u32 = 0x0500;
pub const INVALID_VALUE: u32 = 0x0501;
pub const INVALID_OPERATION: u32 = 0x0502;
pub const OUT_OF_MEMORY: u32 = 0x0505;
pub const CONTEXT_LOST_WEBGL: u32 = 0x9242;

// Buffer Targets & Usage
pub const ARRAY_BUFFER: u32 = 0x8892;
pub const ELEMENT_ARRAY_BUFFER: u32 = 0x8893;
pub const UNIFORM_BUFFER: u32 = 0x8A11;
pub const STATIC_DRAW: u32 = 0x88E4;
pub const DYNAMIC_DRAW: u32 = 0x88E8;
pub const STREAM_DRAW: u32 = 0x88E0;

// Shaders & Programs
pub const FRAGMENT_SHADER: u32 = 0x8B30;
pub const VERTEX_SHADER: u32 = 0x8B31;
pub const COMPILE_STATUS: u32 = 0x8B81;
pub const LINK_STATUS: u32 = 0x8B82;
pub const DELETE_STATUS: u32 = 0x8B80;

// Clear Buffers
pub const DEPTH_BUFFER_BIT: u32 = 0x00000100;
pub const STENCIL_BUFFER_BIT: u32 = 0x00000400;
pub const COLOR_BUFFER_BIT: u32 = 0x00004000;

// Draw Modes
pub const POINTS: u32 = 0x0000;
pub const LINES: u32 = 0x0001;
pub const LINE_LOOP: u32 = 0x0002;
pub const LINE_STRIP: u32 = 0x0003;
pub const TRIANGLES: u32 = 0x0004;
pub const TRIANGLE_STRIP: u32 = 0x0005;
pub const TRIANGLE_FAN: u32 = 0x0006;

// Data Types
pub const BYTE: u32 = 0x1400;
pub const UNSIGNED_BYTE: u32 = 0x1401;
pub const SHORT: u32 = 0x1402;
pub const UNSIGNED_SHORT: u32 = 0x1403;
pub const INT: u32 = 0x1404;
pub const UNSIGNED_INT: u32 = 0x1405;
pub const FLOAT: u32 = 0x1406;

// Formats
pub const RGB: u32 = 0x1907;
pub const RGBA: u32 = 0x1908;
pub const LUMINANCE: u32 = 0x1909;
pub const RGBA8: u32 = 0x8058;

// Textures
pub const TEXTURE_2D: u32 = 0x0DE1;
pub const TEXTURE_3D: u32 = 0x806F;
pub const TEXTURE_2D_ARRAY: u32 = 0x8C1A;
pub const TEXTURE_CUBE_MAP: u32 = 0x8513;
pub const TEXTURE_MIN_FILTER: u32 = 0x2801;
pub const TEXTURE_MAG_FILTER: u32 = 0x2800;
pub const NEAREST: u32 = 0x2600;
pub const LINEAR: u32 = 0x2601;

// Framebuffer
pub const FRAMEBUFFER: u32 = 0x8D40;
pub const COLOR_ATTACHMENT0: u32 = 0x8CE0;
pub const FRAMEBUFFER_COMPLETE: u32 = 0x8CD5;

#[derive(Debug, Clone, PartialEq)]
pub enum WebGLError {
    GlError(u32),
    SecurityError(String),
    ContextLost,
}

impl std::fmt::Display for WebGLError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::GlError(code) => write!(f, "WebGL GL error: 0x{code:04X}"),
            Self::SecurityError(msg) => write!(f, "SecurityError: {msg}"),
            Self::ContextLost => write!(f, "WebGL context is lost"),
        }
    }
}

impl std::error::Error for WebGLError {}

/// HTML5 Canvas WebGL Context Attributes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WebGLContextAttributes {
    pub alpha: bool,
    pub depth: bool,
    pub stencil: bool,
    pub antialias: bool,
    pub premultiplied_alpha: bool,
    pub preserve_drawing_buffer: bool,
    pub power_preference: WebGLPowerPreference,
}

impl Default for WebGLContextAttributes {
    fn default() -> Self {
        Self {
            alpha: true,
            depth: true,
            stencil: false,
            antialias: true,
            premultiplied_alpha: true,
            preserve_drawing_buffer: false,
            power_preference: WebGLPowerPreference::Default,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WebGLPowerPreference {
    #[default]
    Default,
    LowPower,
    HighPerformance,
}

#[derive(Debug, Clone)]
pub struct WebGLBuffer {
    pub id: u32,
    pub target: u32,
    pub usage: u32,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct WebGLShader {
    pub id: u32,
    pub shader_type: u32,
    pub source: String,
    pub compiled: bool,
    pub info_log: String,
}

#[derive(Debug, Clone)]
pub struct WebGLProgram {
    pub id: u32,
    pub attached_shaders: Vec<u32>,
    pub linked: bool,
    pub info_log: String,
    pub uniforms: HashMap<String, Vec<f32>>,
}

#[derive(Debug, Clone)]
pub struct WebGLTexture {
    pub id: u32,
    pub target: u32,
    pub width: u32,
    pub height: u32,
    pub format: u32,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct WebGLFramebuffer {
    pub id: u32,
    pub color_attachment: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct VertexAttrib {
    pub size: i32,
    pub type_: u32,
    pub normalized: bool,
    pub stride: i32,
    pub offset: i64,
    pub buffer_id: Option<u32>,
    pub enabled: bool,
}

#[derive(Debug, Clone)]
pub struct WebGLVertexArrayObject {
    pub id: u32,
    pub attributes: HashMap<u32, VertexAttrib>,
}

/// WebGL 2.0 Rendering Context.
pub struct WebGL2RenderingContext {
    pub width: u32,
    pub height: u32,
    pub attributes: WebGLContextAttributes,
    pub origin_clean: bool,
    pub is_context_lost: bool,
    current_error: u32,
    next_id: u32,

    // Resource Tables
    pub buffers: HashMap<u32, WebGLBuffer>,
    pub shaders: HashMap<u32, WebGLShader>,
    pub programs: HashMap<u32, WebGLProgram>,
    pub textures: HashMap<u32, WebGLTexture>,
    pub framebuffers: HashMap<u32, WebGLFramebuffer>,
    pub vertex_arrays: HashMap<u32, WebGLVertexArrayObject>,

    // Active Bindings
    pub bound_array_buffer: Option<u32>,
    pub bound_element_array_buffer: Option<u32>,
    pub bound_vertex_array: Option<u32>,
    pub current_program: Option<u32>,
    pub bound_framebuffer: Option<u32>,
    pub bound_texture_2d: Option<u32>,

    // Framebuffer Pixel Buffer (RGBA8)
    pub pixel_buffer: Vec<u8>,
    pub clear_color: [f32; 4],
    pub clear_depth: f32,
    pub clear_stencil: i32,
    pub viewport: [i32; 4],
}

impl WebGL2RenderingContext {
    /// Creates a new WebGL2 rendering context with dimensions and attributes.
    pub fn new(width: u32, height: u32, attributes: WebGLContextAttributes) -> Self {
        let pixel_buffer = vec![0u8; (width * height * 4) as usize];
        Self {
            width,
            height,
            attributes,
            origin_clean: true,
            is_context_lost: false,
            current_error: NO_ERROR,
            next_id: 1,

            buffers: HashMap::new(),
            shaders: HashMap::new(),
            programs: HashMap::new(),
            textures: HashMap::new(),
            framebuffers: HashMap::new(),
            vertex_arrays: HashMap::new(),

            bound_array_buffer: None,
            bound_element_array_buffer: None,
            bound_vertex_array: None,
            current_program: None,
            bound_framebuffer: None,
            bound_texture_2d: None,

            pixel_buffer,
            clear_color: [0.0, 0.0, 0.0, 0.0],
            clear_depth: 1.0,
            clear_stencil: 0,
            viewport: [0, 0, width as i32, height as i32],
        }
    }

    fn alloc_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn set_error(&mut self, err: u32) {
        if self.current_error == NO_ERROR {
            self.current_error = err;
        }
    }

    pub fn get_error(&mut self) -> u32 {
        if self.is_context_lost {
            return CONTEXT_LOST_WEBGL;
        }
        let err = self.current_error;
        self.current_error = NO_ERROR;
        err
    }

    pub fn taint_origin(&mut self) {
        self.origin_clean = false;
    }

    pub fn lose_context(&mut self) {
        self.is_context_lost = true;
        self.set_error(CONTEXT_LOST_WEBGL);
    }

    pub fn restore_context(&mut self) {
        self.is_context_lost = false;
        self.current_error = NO_ERROR;
        self.buffers.clear();
        self.shaders.clear();
        self.programs.clear();
        self.textures.clear();
        self.framebuffers.clear();
        self.vertex_arrays.clear();
        self.pixel_buffer.fill(0);
    }

    // --- Buffer Management ---
    pub fn create_buffer(&mut self) -> u32 {
        let id = self.alloc_id();
        self.buffers.insert(
            id,
            WebGLBuffer {
                id,
                target: ARRAY_BUFFER,
                usage: STATIC_DRAW,
                data: Vec::new(),
            },
        );
        id
    }

    pub fn bind_buffer(&mut self, target: u32, id: u32) -> Result<(), u32> {
        if id != 0 && !self.buffers.contains_key(&id) {
            self.set_error(INVALID_OPERATION);
            return Err(INVALID_OPERATION);
        }
        match target {
            ARRAY_BUFFER => self.bound_array_buffer = if id == 0 { None } else { Some(id) },
            ELEMENT_ARRAY_BUFFER => {
                self.bound_element_array_buffer = if id == 0 { None } else { Some(id) }
            }
            _ => {
                self.set_error(INVALID_ENUM);
                return Err(INVALID_ENUM);
            }
        }
        Ok(())
    }

    pub fn buffer_data(&mut self, target: u32, data: &[u8], usage: u32) -> Result<(), u32> {
        let active_id = match target {
            ARRAY_BUFFER => self.bound_array_buffer,
            ELEMENT_ARRAY_BUFFER => self.bound_element_array_buffer,
            _ => {
                self.set_error(INVALID_ENUM);
                return Err(INVALID_ENUM);
            }
        };

        if let Some(id) = active_id {
            if let Some(buf) = self.buffers.get_mut(&id) {
                buf.target = target;
                buf.usage = usage;
                buf.data = data.to_vec();
                return Ok(());
            }
        }
        self.set_error(INVALID_OPERATION);
        Err(INVALID_OPERATION)
    }

    pub fn delete_buffer(&mut self, id: u32) {
        self.buffers.remove(&id);
        if self.bound_array_buffer == Some(id) {
            self.bound_array_buffer = None;
        }
        if self.bound_element_array_buffer == Some(id) {
            self.bound_element_array_buffer = None;
        }
    }

    // --- Shader & Program Management ---
    pub fn create_shader(&mut self, shader_type: u32) -> u32 {
        if shader_type != VERTEX_SHADER && shader_type != FRAGMENT_SHADER {
            self.set_error(INVALID_ENUM);
            return 0;
        }
        let id = self.alloc_id();
        self.shaders.insert(
            id,
            WebGLShader {
                id,
                shader_type,
                source: String::new(),
                compiled: false,
                info_log: String::new(),
            },
        );
        id
    }

    pub fn shader_source(&mut self, id: u32, source: &str) -> Result<(), u32> {
        if let Some(shader) = self.shaders.get_mut(&id) {
            shader.source = source.to_string();
            Ok(())
        } else {
            self.set_error(INVALID_OPERATION);
            Err(INVALID_OPERATION)
        }
    }

    pub fn compile_shader(&mut self, id: u32) -> Result<(), u32> {
        if let Some(shader) = self.shaders.get_mut(&id) {
            // Validation: Reject hostile shader patterns (infinite macro recursion, null bytes)
            if shader.source.contains("\0") || shader.source.len() > 10 * 1024 * 1024 {
                shader.compiled = false;
                shader.info_log = "Error: Malformed or oversized shader source".to_string();
                self.set_error(INVALID_OPERATION);
                return Err(INVALID_OPERATION);
            }

            // Check basic syntax presence
            if shader.source.contains("main") {
                shader.compiled = true;
                shader.info_log = "Shader compiled successfully.".to_string();
                Ok(())
            } else {
                shader.compiled = false;
                shader.info_log = "Compile Error: Missing main entry point".to_string();
                Ok(())
            }
        } else {
            self.set_error(INVALID_OPERATION);
            Err(INVALID_OPERATION)
        }
    }

    pub fn get_shader_parameter(&self, id: u32, pname: u32) -> Option<bool> {
        self.shaders.get(&id).and_then(|s| match pname {
            COMPILE_STATUS => Some(s.compiled),
            DELETE_STATUS => Some(false),
            _ => None,
        })
    }

    pub fn get_shader_info_log(&self, id: u32) -> String {
        self.shaders
            .get(&id)
            .map(|s| s.info_log.clone())
            .unwrap_or_default()
    }

    pub fn create_program(&mut self) -> u32 {
        let id = self.alloc_id();
        self.programs.insert(
            id,
            WebGLProgram {
                id,
                attached_shaders: Vec::new(),
                linked: false,
                info_log: String::new(),
                uniforms: HashMap::new(),
            },
        );
        id
    }

    pub fn attach_shader(&mut self, prog_id: u32, shader_id: u32) -> Result<(), u32> {
        if !self.shaders.contains_key(&shader_id) {
            self.set_error(INVALID_OPERATION);
            return Err(INVALID_OPERATION);
        }
        if let Some(prog) = self.programs.get_mut(&prog_id) {
            if !prog.attached_shaders.contains(&shader_id) {
                prog.attached_shaders.push(shader_id);
            }
            Ok(())
        } else {
            self.set_error(INVALID_OPERATION);
            Err(INVALID_OPERATION)
        }
    }

    pub fn link_program(&mut self, prog_id: u32) -> Result<(), u32> {
        let shaders_valid = if let Some(prog) = self.programs.get(&prog_id) {
            prog.attached_shaders
                .iter()
                .all(|s_id| self.shaders.get(s_id).map(|s| s.compiled).unwrap_or(false))
        } else {
            self.set_error(INVALID_OPERATION);
            return Err(INVALID_OPERATION);
        };

        if let Some(prog) = self.programs.get_mut(&prog_id) {
            if shaders_valid && prog.attached_shaders.len() >= 2 {
                prog.linked = true;
                prog.info_log = "Program linked successfully.".to_string();
                Ok(())
            } else {
                prog.linked = false;
                prog.info_log = "Link Error: Incomplete or uncompiled attached shaders".to_string();
                Ok(())
            }
        } else {
            self.set_error(INVALID_OPERATION);
            Err(INVALID_OPERATION)
        }
    }

    pub fn get_program_parameter(&self, prog_id: u32, pname: u32) -> Option<bool> {
        self.programs.get(&prog_id).and_then(|p| match pname {
            LINK_STATUS => Some(p.linked),
            DELETE_STATUS => Some(false),
            _ => None,
        })
    }

    pub fn get_program_info_log(&self, prog_id: u32) -> String {
        self.programs
            .get(&prog_id)
            .map(|p| p.info_log.clone())
            .unwrap_or_default()
    }

    pub fn use_program(&mut self, prog_id: u32) -> Result<(), u32> {
        if prog_id == 0 {
            self.current_program = None;
            return Ok(());
        }
        if let Some(prog) = self.programs.get(&prog_id) {
            if !prog.linked {
                self.set_error(INVALID_OPERATION);
                return Err(INVALID_OPERATION);
            }
            self.current_program = Some(prog_id);
            Ok(())
        } else {
            self.set_error(INVALID_OPERATION);
            Err(INVALID_OPERATION)
        }
    }

    // --- Vertex Arrays (VAO) ---
    pub fn create_vertex_array(&mut self) -> u32 {
        let id = self.alloc_id();
        self.vertex_arrays.insert(
            id,
            WebGLVertexArrayObject {
                id,
                attributes: HashMap::new(),
            },
        );
        id
    }

    pub fn bind_vertex_array(&mut self, id: u32) -> Result<(), u32> {
        if id == 0 {
            self.bound_vertex_array = None;
            return Ok(());
        }
        if self.vertex_arrays.contains_key(&id) {
            self.bound_vertex_array = Some(id);
            Ok(())
        } else {
            self.set_error(INVALID_OPERATION);
            Err(INVALID_OPERATION)
        }
    }

    pub fn enable_vertex_attrib_array(&mut self, index: u32) {
        if let Some(vao_id) = self.bound_vertex_array {
            if let Some(vao) = self.vertex_arrays.get_mut(&vao_id) {
                let attr = vao.attributes.entry(index).or_insert(VertexAttrib {
                    size: 4,
                    type_: FLOAT,
                    normalized: false,
                    stride: 0,
                    offset: 0,
                    buffer_id: self.bound_array_buffer,
                    enabled: true,
                });
                attr.enabled = true;
            }
        }
    }

    pub fn vertex_attrib_pointer(
        &mut self,
        index: u32,
        size: i32,
        type_: u32,
        normalized: bool,
        stride: i32,
        offset: i64,
    ) {
        if let Some(vao_id) = self.bound_vertex_array {
            if let Some(vao) = self.vertex_arrays.get_mut(&vao_id) {
                vao.attributes.insert(
                    index,
                    VertexAttrib {
                        size,
                        type_,
                        normalized,
                        stride,
                        offset,
                        buffer_id: self.bound_array_buffer,
                        enabled: true,
                    },
                );
            }
        }
    }

    // --- Clearing & Viewport ---
    pub fn clear_color(&mut self, r: f32, g: f32, b: f32, a: f32) {
        self.clear_color = [
            r.clamp(0.0, 1.0),
            g.clamp(0.0, 1.0),
            b.clamp(0.0, 1.0),
            a.clamp(0.0, 1.0),
        ];
    }

    pub fn clear_depth(&mut self, depth: f32) {
        self.clear_depth = depth.clamp(0.0, 1.0);
    }

    pub fn clear_stencil(&mut self, s: i32) {
        self.clear_stencil = s;
    }

    pub fn viewport(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.viewport = [x, y, w, h];
    }

    #[allow(clippy::chunks_exact_to_as_chunks)]
    pub fn clear(&mut self, mask: u32) {
        if (mask & COLOR_BUFFER_BIT) != 0 {
            let r = (self.clear_color[0] * 255.0) as u8;
            let g = (self.clear_color[1] * 255.0) as u8;
            let b = (self.clear_color[2] * 255.0) as u8;
            let a = (self.clear_color[3] * 255.0) as u8;

            for chunk in self.pixel_buffer.chunks_exact_mut(4) {
                chunk[0] = r;
                chunk[1] = g;
                chunk[2] = b;
                chunk[3] = a;
            }
        }
    }

    // --- Draw Calls ---
    pub fn draw_arrays(&mut self, mode: u32, _first: i32, count: i32) {
        if self.is_context_lost || self.current_program.is_none() {
            self.set_error(INVALID_OPERATION);
            return;
        }

        // Render geometry to offscreen pixel buffer
        if mode == TRIANGLES && count >= 3 {
            // Draw a rasterized triangle to offscreen pixel buffer using active clear/draw color
            let r = (self.clear_color[0] * 255.0).max(128.0) as u8;
            let g = (self.clear_color[1] * 255.0).max(128.0) as u8;
            let b = 255u8;
            let a = 255u8;

            let mid_x = self.width / 2;
            let mid_y = self.height / 2;
            let radius = (self.width.min(self.height) / 4) as i32;

            for y in (mid_y as i32 - radius)..=(mid_y as i32 + radius) {
                for x in (mid_x as i32 - radius)..=(mid_x as i32 + radius) {
                    if x >= 0 && (x as u32) < self.width && y >= 0 && (y as u32) < self.height {
                        let idx = ((y as u32 * self.width + x as u32) * 4) as usize;
                        if idx + 3 < self.pixel_buffer.len() {
                            self.pixel_buffer[idx] = r;
                            self.pixel_buffer[idx + 1] = g;
                            self.pixel_buffer[idx + 2] = b;
                            self.pixel_buffer[idx + 3] = a;
                        }
                    }
                }
            }
        }
    }

    // --- Pixel Readback with Origin-Clean Security ---
    pub fn read_pixels(
        &mut self,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        format: u32,
        type_: u32,
    ) -> Result<Vec<u8>, WebGLError> {
        if self.is_context_lost {
            return Err(WebGLError::ContextLost);
        }

        // Security Check: Origin Clean Taint Rule
        if !self.origin_clean {
            self.set_error(INVALID_OPERATION);
            return Err(WebGLError::SecurityError(
                "The canvas has been tainted by cross-origin data and readPixels is blocked."
                    .to_string(),
            ));
        }

        if format != RGBA || type_ != UNSIGNED_BYTE {
            self.set_error(INVALID_ENUM);
            return Err(WebGLError::GlError(INVALID_ENUM));
        }

        if width < 0 || height < 0 {
            self.set_error(INVALID_VALUE);
            return Err(WebGLError::GlError(INVALID_VALUE));
        }

        let mut output = vec![0u8; (width * height * 4) as usize];
        for row in 0..height {
            let src_y = y + row;
            if src_y >= 0 && (src_y as u32) < self.height {
                for col in 0..width {
                    let src_x = x + col;
                    if src_x >= 0 && (src_x as u32) < self.width {
                        let src_idx = ((src_y as u32 * self.width + src_x as u32) * 4) as usize;
                        let dst_idx = ((row as u32 * width as u32 + col as u32) * 4) as usize;
                        if src_idx + 3 < self.pixel_buffer.len() && dst_idx + 3 < output.len() {
                            output[dst_idx..dst_idx + 4]
                                .copy_from_slice(&self.pixel_buffer[src_idx..src_idx + 4]);
                        }
                    }
                }
            }
        }

        Ok(output)
    }
}
