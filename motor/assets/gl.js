/* SPDX-License-Identifier: GPL-3.0-only | Copyright (C) 2026 Ozispro */
  // WebGL: çağrılar ikili bir listeye yazılır, `N.gl('run')` ile toplu çizilir (motor/gl). Yanıt bekleyenlerin hepsi `ask`tan
  // geçer. İş bitince görüntü, 2B çizimde olduğu gibi çizim alanının piksellerine alınır. dom.js'nin içinde, fire.js'den sonra durur.
  if (N.gl('can')) {
    // Adlar ve onaltılık değerleri: iki sürümde ortak olanlar, yalnızca WebGL 2'dekiler
    const pairs = (t) => { const l = t.split(' '), o = {}; for (let i = 0; i < l.length; i += 2) o[l[i]] = parseInt(l[i + 1], 16); return o; };
    const ONE = pairs('DEPTH_BUFFER_BIT 100 STENCIL_BUFFER_BIT 400 COLOR_BUFFER_BIT 4000 POINTS 0 LINES 1 LINE_LOOP 2 LINE_STRIP 3 TRIANGLES 4 TRIANGLE_STRIP 5 TRIANGLE_FAN 6 ZERO 0 ONE 1 SRC_COLOR 300 ONE_MINUS_SRC_COLOR 301 SRC_ALPHA 302 ONE_MINUS_SRC_ALPHA 303 DST_ALPHA 304 ONE_MINUS_DST_ALPHA 305 DST_COLOR 306 ONE_MINUS_DST_COLOR 307 SRC_ALPHA_SATURATE 308 FUNC_ADD 8006 BLEND_EQUATION 8009 BLEND_EQUATION_RGB 8009 BLEND_EQUATION_ALPHA 883d FUNC_SUBTRACT 800a FUNC_REVERSE_SUBTRACT 800b BLEND_DST_RGB 80c8 BLEND_SRC_RGB 80c9 BLEND_DST_ALPHA 80ca BLEND_SRC_ALPHA 80cb CONSTANT_COLOR 8001 ONE_MINUS_CONSTANT_COLOR 8002 CONSTANT_ALPHA 8003 ONE_MINUS_CONSTANT_ALPHA 8004 BLEND_COLOR 8005 ARRAY_BUFFER 8892 ELEMENT_ARRAY_BUFFER 8893 ARRAY_BUFFER_BINDING 8894 ELEMENT_ARRAY_BUFFER_BINDING 8895 STREAM_DRAW 88e0 STATIC_DRAW 88e4 DYNAMIC_DRAW 88e8 BUFFER_SIZE 8764 BUFFER_USAGE 8765 CURRENT_VERTEX_ATTRIB 8626 FRONT 404 BACK 405 FRONT_AND_BACK 408 CULL_FACE b44 BLEND be2 DITHER bd0 STENCIL_TEST b90 DEPTH_TEST b71 SCISSOR_TEST c11 POLYGON_OFFSET_FILL 8037 SAMPLE_ALPHA_TO_COVERAGE 809e SAMPLE_COVERAGE 80a0 NO_ERROR 0 INVALID_ENUM 500 INVALID_VALUE 501 INVALID_OPERATION 502 OUT_OF_MEMORY 505 CW 900 CCW 901 LINE_WIDTH b21 ALIASED_POINT_SIZE_RANGE 846d ALIASED_LINE_WIDTH_RANGE 846e CULL_FACE_MODE b45 FRONT_FACE b46 DEPTH_RANGE b70 DEPTH_WRITEMASK b72 DEPTH_CLEAR_VALUE b73 DEPTH_FUNC b74 STENCIL_CLEAR_VALUE b91 STENCIL_FUNC b92 STENCIL_FAIL b94 STENCIL_PASS_DEPTH_FAIL b95 STENCIL_PASS_DEPTH_PASS b96 STENCIL_REF b97 STENCIL_VALUE_MASK b93 STENCIL_WRITEMASK b98 STENCIL_BACK_FUNC 8800 STENCIL_BACK_FAIL 8801 STENCIL_BACK_PASS_DEPTH_FAIL 8802 STENCIL_BACK_PASS_DEPTH_PASS 8803 STENCIL_BACK_REF 8ca3 STENCIL_BACK_VALUE_MASK 8ca4 STENCIL_BACK_WRITEMASK 8ca5 VIEWPORT ba2 SCISSOR_BOX c10 COLOR_CLEAR_VALUE c22 COLOR_WRITEMASK c23 UNPACK_ALIGNMENT cf5 PACK_ALIGNMENT d05 MAX_TEXTURE_SIZE d33 MAX_VIEWPORT_DIMS d3a SUBPIXEL_BITS d50 RED_BITS d52 GREEN_BITS d53 BLUE_BITS d54 ALPHA_BITS d55 DEPTH_BITS d56 STENCIL_BITS d57 POLYGON_OFFSET_UNITS 2a00 POLYGON_OFFSET_FACTOR 8038 TEXTURE_BINDING_2D 8069 SAMPLE_BUFFERS 80a8 SAMPLES 80a9 SAMPLE_COVERAGE_VALUE 80aa SAMPLE_COVERAGE_INVERT 80ab COMPRESSED_TEXTURE_FORMATS 86a3 DONT_CARE 1100 FASTEST 1101 NICEST 1102 GENERATE_MIPMAP_HINT 8192 BYTE 1400 UNSIGNED_BYTE 1401 SHORT 1402 UNSIGNED_SHORT 1403 INT 1404 UNSIGNED_INT 1405 FLOAT 1406 DEPTH_COMPONENT 1902 ALPHA 1906 RGB 1907 RGBA 1908 LUMINANCE 1909 LUMINANCE_ALPHA 190a UNSIGNED_SHORT_4_4_4_4 8033 UNSIGNED_SHORT_5_5_5_1 8034 UNSIGNED_SHORT_5_6_5 8363 FRAGMENT_SHADER 8b30 VERTEX_SHADER 8b31 MAX_VERTEX_ATTRIBS 8869 MAX_VERTEX_UNIFORM_VECTORS 8dfb MAX_VARYING_VECTORS 8dfc MAX_COMBINED_TEXTURE_IMAGE_UNITS 8b4d MAX_VERTEX_TEXTURE_IMAGE_UNITS 8b4c MAX_TEXTURE_IMAGE_UNITS 8872 MAX_FRAGMENT_UNIFORM_VECTORS 8dfd SHADER_TYPE 8b4f DELETE_STATUS 8b80 LINK_STATUS 8b82 VALIDATE_STATUS 8b83 ATTACHED_SHADERS 8b85 ACTIVE_UNIFORMS 8b86 ACTIVE_ATTRIBUTES 8b89 SHADING_LANGUAGE_VERSION 8b8c CURRENT_PROGRAM 8b8d NEVER 200 LESS 201 EQUAL 202 LEQUAL 203 GREATER 204 NOTEQUAL 205 GEQUAL 206 ALWAYS 207 KEEP 1e00 REPLACE 1e01 INCR 1e02 DECR 1e03 INVERT 150a INCR_WRAP 8507 DECR_WRAP 8508 VENDOR 1f00 RENDERER 1f01 VERSION 1f02 NEAREST 2600 LINEAR 2601 NEAREST_MIPMAP_NEAREST 2700 LINEAR_MIPMAP_NEAREST 2701 NEAREST_MIPMAP_LINEAR 2702 LINEAR_MIPMAP_LINEAR 2703 TEXTURE_MAG_FILTER 2800 TEXTURE_MIN_FILTER 2801 TEXTURE_WRAP_S 2802 TEXTURE_WRAP_T 2803 TEXTURE_2D de1 TEXTURE 1702 TEXTURE_CUBE_MAP 8513 TEXTURE_BINDING_CUBE_MAP 8514 TEXTURE_CUBE_MAP_POSITIVE_X 8515 TEXTURE_CUBE_MAP_NEGATIVE_X 8516 TEXTURE_CUBE_MAP_POSITIVE_Y 8517 TEXTURE_CUBE_MAP_NEGATIVE_Y 8518 TEXTURE_CUBE_MAP_POSITIVE_Z 8519 TEXTURE_CUBE_MAP_NEGATIVE_Z 851a MAX_CUBE_MAP_TEXTURE_SIZE 851c TEXTURE0 84c0 TEXTURE1 84c1 TEXTURE2 84c2 TEXTURE3 84c3 TEXTURE4 84c4 TEXTURE5 84c5 TEXTURE6 84c6 TEXTURE7 84c7 TEXTURE8 84c8 TEXTURE9 84c9 TEXTURE10 84ca TEXTURE11 84cb TEXTURE12 84cc TEXTURE13 84cd TEXTURE14 84ce TEXTURE15 84cf TEXTURE16 84d0 TEXTURE17 84d1 TEXTURE18 84d2 TEXTURE19 84d3 TEXTURE20 84d4 TEXTURE21 84d5 TEXTURE22 84d6 TEXTURE23 84d7 TEXTURE24 84d8 TEXTURE25 84d9 TEXTURE26 84da TEXTURE27 84db TEXTURE28 84dc TEXTURE29 84dd TEXTURE30 84de TEXTURE31 84df ACTIVE_TEXTURE 84e0 REPEAT 2901 CLAMP_TO_EDGE 812f MIRRORED_REPEAT 8370 FLOAT_VEC2 8b50 FLOAT_VEC3 8b51 FLOAT_VEC4 8b52 INT_VEC2 8b53 INT_VEC3 8b54 INT_VEC4 8b55 BOOL 8b56 BOOL_VEC2 8b57 BOOL_VEC3 8b58 BOOL_VEC4 8b59 FLOAT_MAT2 8b5a FLOAT_MAT3 8b5b FLOAT_MAT4 8b5c SAMPLER_2D 8b5e SAMPLER_CUBE 8b60 VERTEX_ATTRIB_ARRAY_ENABLED 8622 VERTEX_ATTRIB_ARRAY_SIZE 8623 VERTEX_ATTRIB_ARRAY_STRIDE 8624 VERTEX_ATTRIB_ARRAY_TYPE 8625 VERTEX_ATTRIB_ARRAY_NORMALIZED 886a VERTEX_ATTRIB_ARRAY_POINTER 8645 VERTEX_ATTRIB_ARRAY_BUFFER_BINDING 889f IMPLEMENTATION_COLOR_READ_TYPE 8b9a IMPLEMENTATION_COLOR_READ_FORMAT 8b9b COMPILE_STATUS 8b81 LOW_FLOAT 8df0 MEDIUM_FLOAT 8df1 HIGH_FLOAT 8df2 LOW_INT 8df3 MEDIUM_INT 8df4 HIGH_INT 8df5 FRAMEBUFFER 8d40 RENDERBUFFER 8d41 RGBA4 8056 RGB5_A1 8057 RGBA8 8058 RGB565 8d62 DEPTH_COMPONENT16 81a5 STENCIL_INDEX8 8d48 DEPTH_STENCIL 84f9 RENDERBUFFER_WIDTH 8d42 RENDERBUFFER_HEIGHT 8d43 RENDERBUFFER_INTERNAL_FORMAT 8d44 RENDERBUFFER_RED_SIZE 8d50 RENDERBUFFER_GREEN_SIZE 8d51 RENDERBUFFER_BLUE_SIZE 8d52 RENDERBUFFER_ALPHA_SIZE 8d53 RENDERBUFFER_DEPTH_SIZE 8d54 RENDERBUFFER_STENCIL_SIZE 8d55 FRAMEBUFFER_ATTACHMENT_OBJECT_TYPE 8cd0 FRAMEBUFFER_ATTACHMENT_OBJECT_NAME 8cd1 FRAMEBUFFER_ATTACHMENT_TEXTURE_LEVEL 8cd2 FRAMEBUFFER_ATTACHMENT_TEXTURE_CUBE_MAP_FACE 8cd3 COLOR_ATTACHMENT0 8ce0 DEPTH_ATTACHMENT 8d00 STENCIL_ATTACHMENT 8d20 DEPTH_STENCIL_ATTACHMENT 821a NONE 0 FRAMEBUFFER_COMPLETE 8cd5 FRAMEBUFFER_INCOMPLETE_ATTACHMENT 8cd6 FRAMEBUFFER_INCOMPLETE_MISSING_ATTACHMENT 8cd7 FRAMEBUFFER_INCOMPLETE_DIMENSIONS 8cd9 FRAMEBUFFER_UNSUPPORTED 8cdd FRAMEBUFFER_BINDING 8ca6 RENDERBUFFER_BINDING 8ca7 MAX_RENDERBUFFER_SIZE 84e8 INVALID_FRAMEBUFFER_OPERATION 506 UNPACK_FLIP_Y_WEBGL 9240 UNPACK_PREMULTIPLY_ALPHA_WEBGL 9241 CONTEXT_LOST_WEBGL 9242 UNPACK_COLORSPACE_CONVERSION_WEBGL 9243 BROWSER_DEFAULT_WEBGL 9244');
    const TWO = { ...pairs('READ_BUFFER c02 UNPACK_ROW_LENGTH cf2 UNPACK_SKIP_ROWS cf3 UNPACK_SKIP_PIXELS cf4 PACK_ROW_LENGTH d02 PACK_SKIP_ROWS d03 PACK_SKIP_PIXELS d04 COLOR 1800 DEPTH 1801 STENCIL 1802 RED 1903 RGB8 8051 RGB10_A2 8059 TEXTURE_BINDING_3D 806a UNPACK_SKIP_IMAGES 806d UNPACK_IMAGE_HEIGHT 806e TEXTURE_3D 806f TEXTURE_WRAP_R 8072 MAX_3D_TEXTURE_SIZE 8073 UNSIGNED_INT_2_10_10_10_REV 8368 MAX_ELEMENTS_VERTICES 80e8 MAX_ELEMENTS_INDICES 80e9 TEXTURE_MIN_LOD 813a TEXTURE_MAX_LOD 813b TEXTURE_BASE_LEVEL 813c TEXTURE_MAX_LEVEL 813d MIN 8007 MAX 8008 DEPTH_COMPONENT24 81a6 MAX_TEXTURE_LOD_BIAS 84fd TEXTURE_COMPARE_MODE 884c TEXTURE_COMPARE_FUNC 884d CURRENT_QUERY 8865 QUERY_RESULT 8866 QUERY_RESULT_AVAILABLE 8867 STREAM_READ 88e1 STREAM_COPY 88e2 STATIC_READ 88e5 STATIC_COPY 88e6 DYNAMIC_READ 88e9 DYNAMIC_COPY 88ea MAX_DRAW_BUFFERS 8824 DRAW_BUFFER0 8825 DRAW_BUFFER1 8826 DRAW_BUFFER2 8827 DRAW_BUFFER3 8828 DRAW_BUFFER4 8829 DRAW_BUFFER5 882a DRAW_BUFFER6 882b DRAW_BUFFER7 882c DRAW_BUFFER8 882d DRAW_BUFFER9 882e DRAW_BUFFER10 882f DRAW_BUFFER11 8830 DRAW_BUFFER12 8831 DRAW_BUFFER13 8832 DRAW_BUFFER14 8833 DRAW_BUFFER15 8834 MAX_FRAGMENT_UNIFORM_COMPONENTS 8b49 MAX_VERTEX_UNIFORM_COMPONENTS 8b4a SAMPLER_3D 8b5f SAMPLER_2D_SHADOW 8b62 FRAGMENT_SHADER_DERIVATIVE_HINT 8b8b PIXEL_PACK_BUFFER 88eb PIXEL_UNPACK_BUFFER 88ec PIXEL_PACK_BUFFER_BINDING 88ed PIXEL_UNPACK_BUFFER_BINDING 88ef FLOAT_MAT2x3 8b65 FLOAT_MAT2x4 8b66 FLOAT_MAT3x2 8b67 FLOAT_MAT3x4 8b68 FLOAT_MAT4x2 8b69 FLOAT_MAT4x3 8b6a SRGB 8c40 SRGB8 8c41 SRGB8_ALPHA8 8c43 COMPARE_REF_TO_TEXTURE 884e RGBA32F 8814 RGB32F 8815 RGBA16F 881a RGB16F 881b VERTEX_ATTRIB_ARRAY_INTEGER 88fd MAX_ARRAY_TEXTURE_LAYERS 88ff MIN_PROGRAM_TEXEL_OFFSET 8904 MAX_PROGRAM_TEXEL_OFFSET 8905 MAX_VARYING_COMPONENTS 8b4b TEXTURE_2D_ARRAY 8c1a TEXTURE_BINDING_2D_ARRAY 8c1d R11F_G11F_B10F 8c3a UNSIGNED_INT_10F_11F_11F_REV 8c3b RGB9_E5 8c3d UNSIGNED_INT_5_9_9_9_REV 8c3e TRANSFORM_FEEDBACK_BUFFER_MODE 8c7f MAX_TRANSFORM_FEEDBACK_SEPARATE_COMPONENTS 8c80 TRANSFORM_FEEDBACK_VARYINGS 8c83 TRANSFORM_FEEDBACK_BUFFER_START 8c84 TRANSFORM_FEEDBACK_BUFFER_SIZE 8c85 TRANSFORM_FEEDBACK_PRIMITIVES_WRITTEN 8c88 RASTERIZER_DISCARD 8c89 MAX_TRANSFORM_FEEDBACK_INTERLEAVED_COMPONENTS 8c8a MAX_TRANSFORM_FEEDBACK_SEPARATE_ATTRIBS 8c8b INTERLEAVED_ATTRIBS 8c8c SEPARATE_ATTRIBS 8c8d TRANSFORM_FEEDBACK_BUFFER 8c8e TRANSFORM_FEEDBACK_BUFFER_BINDING 8c8f RGBA32UI 8d70 RGB32UI 8d71 RGBA16UI 8d76 RGB16UI 8d77 RGBA8UI 8d7c RGB8UI 8d7d RGBA32I 8d82 RGB32I 8d83 RGBA16I 8d88 RGB16I 8d89 RGBA8I 8d8e RGB8I 8d8f RED_INTEGER 8d94 RGB_INTEGER 8d98 RGBA_INTEGER 8d99 SAMPLER_2D_ARRAY 8dc1 SAMPLER_2D_ARRAY_SHADOW 8dc4 SAMPLER_CUBE_SHADOW 8dc5 UNSIGNED_INT_VEC2 8dc6 UNSIGNED_INT_VEC3 8dc7 UNSIGNED_INT_VEC4 8dc8 INT_SAMPLER_2D 8dca INT_SAMPLER_3D 8dcb INT_SAMPLER_CUBE 8dcc INT_SAMPLER_2D_ARRAY 8dcf UNSIGNED_INT_SAMPLER_2D 8dd2 UNSIGNED_INT_SAMPLER_3D 8dd3 UNSIGNED_INT_SAMPLER_CUBE 8dd4 UNSIGNED_INT_SAMPLER_2D_ARRAY 8dd7 DEPTH_COMPONENT32F 8cac DEPTH32F_STENCIL8 8cad FLOAT_32_UNSIGNED_INT_24_8_REV 8dad FRAMEBUFFER_ATTACHMENT_COLOR_ENCODING 8210 FRAMEBUFFER_ATTACHMENT_COMPONENT_TYPE 8211 FRAMEBUFFER_ATTACHMENT_RED_SIZE 8212 FRAMEBUFFER_ATTACHMENT_GREEN_SIZE 8213 FRAMEBUFFER_ATTACHMENT_BLUE_SIZE 8214 FRAMEBUFFER_ATTACHMENT_ALPHA_SIZE 8215 FRAMEBUFFER_ATTACHMENT_DEPTH_SIZE 8216 FRAMEBUFFER_ATTACHMENT_STENCIL_SIZE 8217 FRAMEBUFFER_DEFAULT 8218 UNSIGNED_INT_24_8 84fa DEPTH24_STENCIL8 88f0 UNSIGNED_NORMALIZED 8c17 DRAW_FRAMEBUFFER_BINDING 8ca6 READ_FRAMEBUFFER 8ca8 DRAW_FRAMEBUFFER 8ca9 READ_FRAMEBUFFER_BINDING 8caa RENDERBUFFER_SAMPLES 8cab FRAMEBUFFER_ATTACHMENT_TEXTURE_LAYER 8cd4 MAX_COLOR_ATTACHMENTS 8cdf COLOR_ATTACHMENT1 8ce1 COLOR_ATTACHMENT2 8ce2 COLOR_ATTACHMENT3 8ce3 COLOR_ATTACHMENT4 8ce4 COLOR_ATTACHMENT5 8ce5 COLOR_ATTACHMENT6 8ce6 COLOR_ATTACHMENT7 8ce7 COLOR_ATTACHMENT8 8ce8 COLOR_ATTACHMENT9 8ce9 COLOR_ATTACHMENT10 8cea COLOR_ATTACHMENT11 8ceb COLOR_ATTACHMENT12 8cec COLOR_ATTACHMENT13 8ced COLOR_ATTACHMENT14 8cee COLOR_ATTACHMENT15 8cef FRAMEBUFFER_INCOMPLETE_MULTISAMPLE 8d56 MAX_SAMPLES 8d57 HALF_FLOAT 140b RG 8227 RG_INTEGER 8228 R8 8229 RG8 822b R16F 822d R32F 822e RG16F 822f RG32F 8230 R8I 8231 R8UI 8232 R16I 8233 R16UI 8234 R32I 8235 R32UI 8236 RG8I 8237 RG8UI 8238 RG16I 8239 RG16UI 823a RG32I 823b RG32UI 823c VERTEX_ARRAY_BINDING 85b5 R8_SNORM 8f94 RG8_SNORM 8f95 RGB8_SNORM 8f96 RGBA8_SNORM 8f97 SIGNED_NORMALIZED 8f9c COPY_READ_BUFFER 8f36 COPY_WRITE_BUFFER 8f37 COPY_READ_BUFFER_BINDING 8f36 COPY_WRITE_BUFFER_BINDING 8f37 UNIFORM_BUFFER 8a11 UNIFORM_BUFFER_BINDING 8a28 UNIFORM_BUFFER_START 8a29 UNIFORM_BUFFER_SIZE 8a2a MAX_VERTEX_UNIFORM_BLOCKS 8a2b MAX_FRAGMENT_UNIFORM_BLOCKS 8a2d MAX_COMBINED_UNIFORM_BLOCKS 8a2e MAX_UNIFORM_BUFFER_BINDINGS 8a2f MAX_UNIFORM_BLOCK_SIZE 8a30 MAX_COMBINED_VERTEX_UNIFORM_COMPONENTS 8a31 MAX_COMBINED_FRAGMENT_UNIFORM_COMPONENTS 8a33 UNIFORM_BUFFER_OFFSET_ALIGNMENT 8a34 ACTIVE_UNIFORM_BLOCKS 8a36 UNIFORM_TYPE 8a37 UNIFORM_SIZE 8a38 UNIFORM_BLOCK_INDEX 8a3a UNIFORM_OFFSET 8a3b UNIFORM_ARRAY_STRIDE 8a3c UNIFORM_MATRIX_STRIDE 8a3d UNIFORM_IS_ROW_MAJOR 8a3e UNIFORM_BLOCK_BINDING 8a3f UNIFORM_BLOCK_DATA_SIZE 8a40 UNIFORM_BLOCK_ACTIVE_UNIFORMS 8a42 UNIFORM_BLOCK_ACTIVE_UNIFORM_INDICES 8a43 UNIFORM_BLOCK_REFERENCED_BY_VERTEX_SHADER 8a44 UNIFORM_BLOCK_REFERENCED_BY_FRAGMENT_SHADER 8a46 INVALID_INDEX ffffffff MAX_VERTEX_OUTPUT_COMPONENTS 9122 MAX_FRAGMENT_INPUT_COMPONENTS 9125 MAX_SERVER_WAIT_TIMEOUT 9111 OBJECT_TYPE 9112 SYNC_CONDITION 9113 SYNC_STATUS 9114 SYNC_FLAGS 9115 SYNC_FENCE 9116 SYNC_GPU_COMMANDS_COMPLETE 9117 UNSIGNALED 9118 SIGNALED 9119 ALREADY_SIGNALED 911a TIMEOUT_EXPIRED 911b CONDITION_SATISFIED 911c WAIT_FAILED 911d SYNC_FLUSH_COMMANDS_BIT 1 VERTEX_ATTRIB_ARRAY_DIVISOR 88fe ANY_SAMPLES_PASSED 8c2f ANY_SAMPLES_PASSED_CONSERVATIVE 8d6a SAMPLER_BINDING 8919 RGB10_A2UI 906f INT_2_10_10_10_REV 8d9f TRANSFORM_FEEDBACK 8e22 TRANSFORM_FEEDBACK_PAUSED 8e23 TRANSFORM_FEEDBACK_ACTIVE 8e24 TRANSFORM_FEEDBACK_BINDING 8e25 TEXTURE_IMMUTABLE_FORMAT 912f MAX_ELEMENT_INDEX 8d6b TEXTURE_IMMUTABLE_LEVELS 82df MAX_CLIENT_WAIT_TIMEOUT_WEBGL 9247'), TIMEOUT_IGNORED: -1 };
    // Ad türleri: motor/gl'deki sırayla
    const KINDS = { Buffer: 0, Texture: 1, Program: 2, Shader: 3, Framebuffer: 4, Renderbuffer: 5, VertexArrayObject: 6, Sampler: 7, Query: 8, TransformFeedback: 9 }, LETTERS = 'BTPSFRVAQX';
    const secret = {}, C = {};
    // Bir süredir çizilmeyen alanlar belleği geri verir (webgl.rs, 'rest')
    let resting = false; const rest = () => { if ((resting = N.gl('rest'))) setTimeout(rest, 4000); };
    for (const k of [...Object.keys(KINDS), 'UniformLocation', 'Sync', 'ActiveInfo', 'ShaderPrecisionFormat']) { C[k] = class { constructor(s) { if (s !== secret) throw new TypeError('Illegal constructor'); } }; Object.defineProperty(C[k], 'name', { value: 'WebGL' + k }); Object.defineProperty(C[k].prototype, Symbol.toStringTag, { value: 'WebGL' + k, configurable: true }); give({ ['WebGL' + k]: C[k] }); }
    const thing = (k, o) => { const v = new C[k](secret); for (const n in o) if (n[0] === '$') Object.defineProperty(v, n, { value: o[n], writable: true }); else v[n] = o[n]; return v; };

    const CAPS = new Set([0xBE2, 0xB44, 0xB71, 0xBD0, 0x8037, 0x809E, 0x80A0, 0xC11, 0xB90]), DISCARD = 0x8C89;
    const FLOATS = { 0xB21: 1, 0xB73: 1, 0x8038: 1, 0x2A00: 1, 0x80AA: 1, 0x84FD: 1, 0x84FF: 1, 0x846E: 2, 0x846D: 2, 0xB70: 2, 0x8005: 4, 0xC22: 4 }, INTS = { 0xBA2: 4, 0xC10: 4, 0xD3A: 2 }, BOOLS = { 0xB72: 1, 0x80AB: 1, 0x8E23: 1, 0x8E24: 1, 0xC23: 4 };
    // Bağlı nesneyi soran ayarlar → bağlandığı yer
    const BOUND = { 0x8894: 0x8892, 0x8F36: 0x8F36, 0x8F37: 0x8F37, 0x88ED: 0x88EB, 0x88EF: 0x88EC, 0x8A28: 0x8A11, 0x8C8F: 0x8C8E }, TEXS = { 0x8069: 0xDE1, 0x8514: 0x8513, 0x806A: 0x806F, 0x8C1D: 0x8C1A };
    const SIZES = { 0x1400: 1, 0x1401: 1, 0x1402: 2, 0x1403: 2, 0x140B: 2, 0x8D61: 2, 0x1404: 4, 0x1405: 4, 0x1406: 4 }, PARTS = { 0x1903: 1, 0x8D94: 1, 0x1902: 1, 0x1906: 1, 0x1909: 1, 0x8227: 2, 0x8228: 2, 0x190A: 2, 0x1907: 3, 0x8D98: 3, 0x8C40: 3, 0x1908: 4, 0x8D99: 4, 0x8C42: 4 };
    const dot = (f, t) => (SIZES[t] ? SIZES[t] * (PARTS[f] || 4) : t === 0x8033 || t === 0x8034 || t === 0x8363 ? 2 : t === 0x8DAD ? 8 : 4);
    const EMPTY = new Uint8Array(0), utf = new TextEncoder();
    const raw = (v) => (v instanceof ArrayBuffer || typeof SharedArrayBuffer === 'function' && v instanceof SharedArrayBuffer ? new Uint8Array(v) : ArrayBuffer.isView(v) ? new Uint8Array(v.buffer, v.byteOffset, v.byteLength) : null);
    // WebGL 2'de verinin bir bölümü verilebilir: başlangıç ve uzunluk öğe sayısıdır
    const part = (v, off = 0, n = 0) => { const b = raw(v), s = v.BYTES_PER_ELEMENT || 1; return b && (off || n) ? b.subarray(off * s, n ? (off + n) * s : undefined) : b; };

    class Base {
      constructor(s, c, two, o) {
        if (s !== secret) throw new TypeError('Illegal constructor');
        const hide = (k, v) => Object.defineProperty(this, k, { value: v, writable: true });
        Object.defineProperty(this, 'canvas', { value: c, enumerable: true });
        hide('$two', two); hide('$o', o); hide('$n', 0); hide('$ids', 0); hide('$err', []); hide('$ext', new Map()); hide('$old', false); hide('$wait', false); hide('$drawn', false);
        hide('$U', new Uint32Array(16384)); hide('$F', new Float32Array(this.$U.buffer)); hide('$B', new Uint8Array(this.$U.buffer));
        hide('$prog', null); hide('$unit', 0); hide('$tex', new Map()); hide('$smp', new Map()); hide('$buf', new Map()); hide('$ranges', new Map()); hide('$fb', [null, null]); hide('$rb', null); hide('$tf', null); hide('$qs', new Map());
        hide('$zero', { $at: [], $el: null }); hide('$vao', null); hide('$cur', new Map());
        hide('$ps', { 0xCF5: 4, 0xD05: 4, 0x9243: 0x9244 }); hide('$size', [1, 1]);
      }
      get drawingBufferWidth() { return this.$size[0]; } get drawingBufferHeight() { return this.$size[1]; } get drawingBufferColorSpace() { return 'srgb'; } set drawingBufferColorSpace(v) {} get unpackColorSpace() { return 'srgb'; } set unpackColorSpace(v) {}

      // ---- komut listesi ----
      $room(n) { if (this.$n + n <= this.$U.length) return; this.$run(); if (n > this.$U.length) { this.$U = new Uint32Array(n + 1024); this.$F = new Float32Array(this.$U.buffer); this.$B = new Uint8Array(this.$U.buffer); } }
      $run() { if (this.$n) { const n = this.$n; this.$n = 0; N.gl('run', this.canvas.$kz, this.$U.subarray(0, n)); if (this.$U.length > 1 << 20) { this.$U = new Uint32Array(16384); this.$F = new Float32Array(this.$U.buffer); this.$B = new Uint8Array(this.$U.buffer); } } }
      $op(o, ...a) { this.$room(a.length + 2); const U = this.$U; let n = this.$n; U[n++] = o; U[n++] = a.length; for (const v of a) U[n++] = v; this.$n = n; }
      // Sonuna veri eklenen komut
      $data(o, a, d) { const w = (d.length + 3) >> 2; this.$room(a.length + 3 + w); const U = this.$U; let n = this.$n; U[n++] = o; U[n++] = a.length + 1 + w; for (const v of a) U[n++] = v; U[n++] = d.length; if (w) { U[n + w - 1] = 0; this.$B.set(d, n * 4); } this.$n = n + w; }
      $ask(...a) { this.$run(); const r = N.gl('ask', this.canvas.$kz, Uint32Array.from(a)); return typeof r === 'string' ? JSON.parse(r) : r; }
      $bad(e) { if (!this.$err.includes(e)) this.$err.push(e); return null; }
      // Nesnenin numarası; yabancı ya da silinmiş nesnede -1
      $id(o, k) { if (o === null || o === undefined) return 0; if (!(o instanceof C[k])) throw new TypeError(`WebGL${k} bekleniyordu`); if (o.$c !== this || o.$dead) { this.$bad(0x502); return -1; } return o.$i; }
      $new(k, x = 0) { const i = ++this.$ids; this.$op(200, KINDS[k], i, x); return thing(k, { $c: this, $i: i, $dead: false, $seen: false, $size: 0, $info: null, $kind: x, $log: null }); }
      $del(o, k) { if (!o) return false; const i = this.$id(o, k); if (i <= 0) return false; this.$op(201, KINDS[k], i); o.$dead = true; return true; }

      // Görüntü değişti: iş bitince çizim alanına alınır
      $mark() { if (this.$old) { this.$old = false; this.$op(225); } if (this.$fb[0] === null) this.$show(); }
      $show() { if (!this.$drawn) { this.$drawn = true; boards.add(this); if (!due) { due = true; queueMicrotask(paintAll); } } }
      $_f() { if (!this.$drawn) return void this.$run(); this.$drawn = false; this.$run(); N.gl('show', this.canvas.$kz); if (!resting) { resting = true; setTimeout(rest, 4000); } if (!this.$o.preserveDrawingBuffer && !this.$wait) { this.$wait = true; setTimeout(() => { this.$wait = false; this.$old = true; }, 0); } }
      $_r() { this.$run(); const v = N.gl('size', this.canvas.$kz, this.canvas.width, this.canvas.height); if (v) this.$size = v; this.$old = false; this.$show(); }

      getContextAttributes() { return { ...this.$o }; } isContextLost() { return false; }
      getError() { if (this.$err.length) return this.$err.shift(); return this.$ask(0) || 0; }
      flush() { this.$run(); } finish() { this.$ask(0xFFFF); } clear(m) { this.$mark(); this.$op(OPS.clear, m); }

      // ---- ayarlar ----
      enable(c) { if (CAPS.has(c) || this.$two && c === DISCARD) this.$op(OPS.enable, c); else this.$bad(0x500); } disable(c) { if (CAPS.has(c) || this.$two && c === DISCARD) this.$op(OPS.disable, c); else this.$bad(0x500); } isEnabled(c) { return CAPS.has(c) || this.$two && c === DISCARD ? !!this.$ask(17, c) : (this.$bad(0x500), false); }
      hint(a, b) { if (a === 0x8192 || a === 0x8B8B) this.$op(OPS.hint, a, b); else this.$bad(0x500); }
      pixelStorei(k, v) { if (k === 0x9240 || k === 0x9241) v = !!v; else v = v | 0; if ((k === 0xCF5 || k === 0xD05) && ![1, 2, 4, 8].includes(v)) return void this.$bad(0x501); this.$ps[k] = v; }
      $own(k) { return k === 0x9245 || k === 0x9246 ? this.$ask(3, k === 0x9245 ? 0x1F00 : 0x1F01, 3, 1) : undefined; }
      getParameter(k) {
        const p = this.$ps[k], v = this.$vao || this.$zero;
        if (k in BOUND) return this.$buf.get(BOUND[k]) || null; if (k in TEXS) return this.$tex.get(this.$unit + ':' + TEXS[k]) || null;
        switch (k) {
          case 0x1F00: return 'KızılFire'; case 0x1F01: return 'KızılFire WebGL'; case 0x1F02: return this.$two ? 'WebGL 2.0 (KızılFire)' : 'WebGL 1.0 (KızılFire)'; case 0x8B8C: return this.$two ? 'WebGL GLSL ES 3.00 (KızılFire)' : 'WebGL GLSL ES 1.0 (KızılFire)';
          case 0x9245: case 0x9246: return this.$own(k);
          case 0x86A3: return new Uint32Array([...this.$ext.keys()].includes('WEBGL_compressed_texture_s3tc') ? [0x83F0, 0x83F1, 0x83F2, 0x83F3] : []);
          case 0x84E0: return 0x84C0 + this.$unit; case 0x8B8D: return this.$prog; case 0x8895: return v.$el; case 0x85B5: return this.$vao; case 0x8CA6: return this.$fb[0]; case 0x8CAA: return this.$fb[1]; case 0x8CA7: return this.$rb; case 0x8919: return this.$smp.get(this.$unit) || null; case 0x8E25: return this.$tf;
          case 0x9240: case 0x9241: return !!p; case 0x9243: case 0xCF5: case 0xD05: return p;
          case 0xCF2: case 0xCF3: case 0xCF4: case 0x806E: case 0x806D: case 0xD02: case 0xD03: case 0xD04: return p || 0;
          case 0xD52: case 0xD53: case 0xD54: if (!this.$fb[0]) return 8; break; case 0xD55: if (!this.$fb[0]) return this.$o.alpha ? 8 : 0; break; case 0xD56: if (!this.$fb[0]) return this.$o.depth ? 24 : 0; break; case 0xD57: if (!this.$fb[0]) return this.$o.stencil ? 8 : 0; break;
          case 0xC02: if (!this.$fb[1]) return 0x405; break; case 0x8825: if (!this.$fb[0]) return 0x405; break; case 0x9247: return 0; case 0x9111: return 0;
        }
        if (CAPS.has(k) || k === DISCARD) return this.isEnabled(k);
        if (k in BOOLS) { const l = this.$ask(3, k, 2, BOOLS[k]); return BOOLS[k] > 1 ? l : l[0]; }
        if (k in FLOATS) { const l = this.$ask(3, k, 1, FLOATS[k]); return FLOATS[k] > 1 ? new Float32Array(l) : l[0]; }
        if (k in INTS) return new Int32Array(this.$ask(3, k, 0, INTS[k]));
        const l = this.$ask(3, k, 0, 1)[0]; return [0xB93, 0xB98, 0x8CA4, 0x8CA5].includes(k) ? l >>> 0 : l;
      }
      getSupportedExtensions() { return Object.keys(this.$exts()); }
      $exts() {
        if (this.$list) return this.$list; const has = new Set(this.$ask(15) || []), l = {}, on = (n, ok = true, f = {}) => { if (ok) l[n] = f; }, two = this.$two, g = this;
        const linear = has.has('GL_OES_texture_float_linear'), into = has.has('GL_EXT_color_buffer_float'), soft = into || has.has('GL_EXT_color_buffer_half_float');
        on('EXT_texture_filter_anisotropic', has.has('GL_EXT_texture_filter_anisotropic'), { TEXTURE_MAX_ANISOTROPY_EXT: 0x84FE, MAX_TEXTURE_MAX_ANISOTROPY_EXT: 0x84FF }); on('OES_texture_float_linear', linear); on('WEBGL_debug_renderer_info', true, { UNMASKED_VENDOR_WEBGL: 0x9245, UNMASKED_RENDERER_WEBGL: 0x9246 }); on('WEBGL_lose_context', true, { loseContext() {}, restoreContext() {} }); on('EXT_float_blend', has.has('GL_EXT_float_blend'));
        on('WEBGL_compressed_texture_s3tc', has.has('GL_EXT_texture_compression_s3tc'), { COMPRESSED_RGB_S3TC_DXT1_EXT: 0x83F0, COMPRESSED_RGBA_S3TC_DXT1_EXT: 0x83F1, COMPRESSED_RGBA_S3TC_DXT3_EXT: 0x83F2, COMPRESSED_RGBA_S3TC_DXT5_EXT: 0x83F3 });
        on('EXT_color_buffer_half_float', soft, { RGBA16F_EXT: 0x881A, RGB16F_EXT: 0x881B, FRAMEBUFFER_ATTACHMENT_COMPONENT_TYPE_EXT: 0x8211, UNSIGNED_NORMALIZED_EXT: 0x8C17 });
        if (two) on('EXT_color_buffer_float', into);
        else {
          on('OES_texture_float'); on('OES_texture_half_float', true, { HALF_FLOAT_OES: 0x8D61 }); on('OES_texture_half_float_linear'); on('OES_standard_derivatives', has.has('GL_OES_standard_derivatives'), { FRAGMENT_SHADER_DERIVATIVE_HINT_OES: 0x8B8B }); on('OES_element_index_uint'); on('EXT_blend_minmax', true, { MIN_EXT: 0x8007, MAX_EXT: 0x8008 }); on('WEBGL_depth_texture', true, { UNSIGNED_INT_24_8_WEBGL: 0x84FA }); on('WEBGL_color_buffer_float', into, { RGBA32F_EXT: 0x8814, FRAMEBUFFER_ATTACHMENT_COMPONENT_TYPE_EXT: 0x8211, UNSIGNED_NORMALIZED_EXT: 0x8C17 });
          on('EXT_shader_texture_lod', has.has('GL_EXT_shader_texture_lod')); on('EXT_frag_depth', has.has('GL_EXT_frag_depth'));
          on('OES_vertex_array_object', true, { VERTEX_ARRAY_BINDING_OES: 0x85B5, createVertexArrayOES: () => g.$new('VertexArrayObject'), deleteVertexArrayOES: (v) => G2.deleteVertexArray.call(g, v), isVertexArrayOES: (v) => G2.isVertexArray.call(g, v), bindVertexArrayOES: (v) => G2.bindVertexArray.call(g, v) });
          on('ANGLE_instanced_arrays', true, { VERTEX_ATTRIB_ARRAY_DIVISOR_ANGLE: 0x88FE, drawArraysInstancedANGLE: (...a) => G2.drawArraysInstanced.apply(g, a), drawElementsInstancedANGLE: (...a) => G2.drawElementsInstanced.apply(g, a), vertexAttribDivisorANGLE: (i, d) => G2.vertexAttribDivisor.call(g, i, d) });
        }
        Object.defineProperty(this, '$list', { value: l }); return l;
      }
      getExtension(n) { const l = this.$exts(), k = Object.keys(l).find((k) => k.toLowerCase() === String(n).toLowerCase()); if (!k) return null; if (!this.$ext.has(k)) this.$ext.set(k, Object.assign(Object.create({ [Symbol.toStringTag]: k }), l[k])); return this.$ext.get(k); }

      // ---- tamponlar ----
      bindBuffer(t, o) { const i = this.$id(o, 'Buffer'); if (i < 0) return; if (o) o.$seen = true; if (t === 0x8893) (this.$vao || this.$zero).$el = o || null; else this.$buf.set(t, o || null); this.$op(202, t, i); }
      $at(t) { return t === 0x8893 ? (this.$vao || this.$zero).$el : this.$buf.get(t) || null; }
      bufferData(t, d, u, off, n) { const b = this.$at(t); if (!b) return void this.$bad(0x502); if (d === null || d === undefined) return void this.$bad(0x501); const v = typeof d === 'object' ? part(d, off, n) : null; b.$size = v ? v.length : +d; if (!v && !(d >= 0)) return void this.$bad(0x501); if (v) this.$data(205, [t, u, v.length, 1], v); else this.$op(205, t, u, d, 0); }
      bufferSubData(t, at, d, off, n) { if (!d) return; if (!(at >= 0)) return void this.$bad(0x501); this.$data(206, [t, at], part(d, off, n)); }
      getBufferParameter(t, k) { const b = this.$at(t); return b ? k === 0x8764 ? b.$size : k === 0x8765 ? 0x88E4 : null : this.$bad(0x502); }
      vertexAttribPointer(i, size, type, norm, stride, off) { this.$ptr(i, size, type, norm, stride, off, 0); }
      $ptr(i, size, type, norm, stride, off, int) { const b = this.$buf.get(0x8892); if (!b) { if (off) this.$bad(0x502); return; } const a = (this.$vao || this.$zero).$at; a[i] = { ...a[i], size, type, norm: !!norm, stride, off, int: !!int, buf: b }; this.$op(209, i, size, type, norm ? 1 : 0, stride, off, int); }
      enableVertexAttribArray(i) { const a = (this.$vao || this.$zero).$at; a[i] = { ...a[i], on: true }; this.$op(210, i, 1); } disableVertexAttribArray(i) { const a = (this.$vao || this.$zero).$at; a[i] = { ...a[i], on: false }; this.$op(210, i, 0); }
      getVertexAttrib(i, k) { const a = (this.$vao || this.$zero).$at[i] || {}; switch (k) { case 0x8622: return !!a.on; case 0x8623: return a.size || 4; case 0x8624: return a.stride || 0; case 0x8625: return a.type || 0x1406; case 0x886A: return !!a.norm; case 0x889F: return a.buf || null; case 0x88FE: return a.div || 0; case 0x88FD: return !!a.int; case 0x8626: return this.$cur.get(i) || new Float32Array([0, 0, 0, 1]); } return this.$bad(0x500); }
      getVertexAttribOffset(i) { return (this.$vao || this.$zero).$at[i]?.off || 0; }
      drawArrays(m, f, n) { this.$mark(); this.$op(212, m, f, n, 0); } drawElements(m, n, t, o) { this.$mark(); this.$op(213, m, n, t, o, 0); }

      // ---- gölgelendiriciler ----
      createShader(t) { return t === 0x8B31 || t === 0x8B30 ? this.$new('Shader', t) : this.$bad(0x500); } createProgram() { const p = this.$new('Program'); Object.defineProperty(p, '$sh', { value: new Set() }); return p; }
      shaderSource(s, t) { const i = this.$id(s, 'Shader'); if (i > 0) { Object.defineProperty(s, '$src', { value: String(t), configurable: true }); this.$data(207, [i], utf.encode(String(t))); } } getShaderSource(s) { return s.$src ?? ''; }
      compileShader(s) { const i = this.$id(s, 'Shader'); if (i > 0) { s.$log = null; this.$op(OPS.compileShader, i); } }
      $shader(s) { const i = this.$id(s, 'Shader'); return i > 0 ? s.$log ||= this.$ask(1, i) : {}; }
      getShaderParameter(s, k) { return k === 0x8B81 ? !!this.$shader(s).ok : k === 0x8B4F ? s.$kind : k === 0x8B80 ? s.$dead : this.$bad(0x500); } getShaderInfoLog(s) { return this.$shader(s).log ?? ''; }
      getShaderPrecisionFormat(s, p) { const [a, b, c] = this.$ask(7, s, p); return thing('ShaderPrecisionFormat', { rangeMin: a, rangeMax: b, precision: c }); }
      attachShader(p, s) { const i = this.$id(p, 'Program'), j = this.$id(s, 'Shader'); if (i > 0 && j > 0) { p.$sh.add(s); this.$op(OPS.attachShader, i, j); } } detachShader(p, s) { const i = this.$id(p, 'Program'); if (i > 0 && s && !s.$dead && p.$sh.delete(s)) this.$op(OPS.detachShader, i, s.$i); } getAttachedShaders(p) { return [...p.$sh]; }
      bindAttribLocation(p, n, t) { const i = this.$id(p, 'Program'); if (i > 0) this.$data(208, [i, n], utf.encode(t)); }
      linkProgram(p) { const i = this.$id(p, 'Program'); if (i > 0) { p.$info = null; this.$op(223, i); } } useProgram(p) { const i = this.$id(p, 'Program'); if (i >= 0) { this.$prog = p || null; this.$op(224, i); } }
      $of(p) { const i = this.$id(p, 'Program'); return i > 0 ? p.$info ||= this.$ask(2, i) : { a: [], u: [], b: [], x: [], log: '' }; }
      getProgramParameter(p, k) { switch (k) { case 0x8B80: return p.$dead; case 0x8B85: return p.$sh.size; } const o = this.$of(p); switch (k) { case 0x8B82: return !!o.ok; case 0x8B83: return !!o.valid; case 0x8B89: return o.a.length; case 0x8B86: return o.u.length; case 0x8A36: return o.b.length; case 0x8C83: return o.x.length; } return this.$bad(0x500); }
      validateProgram(p) { const i = this.$id(p, 'Program'); if (i > 0) { p.$info = null; this.$op(OPS.validateProgram, i); } } getProgramInfoLog(p) { return this.$of(p).log; }
      $active(l, i) { const v = l[i]; return v ? thing('ActiveInfo', { name: v[0], size: v[1], type: v[2] }) : this.$bad(0x501); } getActiveAttrib(p, i) { return this.$active(this.$of(p).a, i); } getActiveUniform(p, i) { return this.$active(this.$of(p).u, i); }
      getAttribLocation(p, n) { return this.$of(p).a.find((a) => a[0] === n)?.[3] ?? -1; }
      getUniformLocation(p, n) {
        const o = this.$of(p); n = String(n); if (!o.at) { const m = o.at = new Map(); for (const [k, , t, l] of o.u) { if (k.endsWith('[0]')) { const b = k.slice(0, -3); m.set(b, [l[0], t]); l.forEach((v, i) => m.set(`${b}[${i}]`, [v, t])); } else m.set(k, [l[0], t]); } }
        const v = o.at.get(n); return v && v[0] >= 0 ? thing('UniformLocation', { $p: p, $o: o, $i: v[0], $t: v[1] }) : null;
      }
      // Yer, kullanılan programın mı? null sessizce atlanır
      $loc(l) { if (l === null || l === undefined) return -1; if (!(l instanceof C.UniformLocation)) throw new TypeError('WebGLUniformLocation bekleniyordu'); if (l.$p !== this.$prog || l.$p.$info !== l.$o) { this.$bad(0x502); return -1; } return l.$i; }
      getUniform(p, l) { const t = l.$t, n = { 0x8B50: 2, 0x8B53: 2, 0x8B57: 2, 0x8DC6: 2, 0x8B51: 3, 0x8B54: 3, 0x8B58: 3, 0x8DC7: 3, 0x8B52: 4, 0x8B55: 4, 0x8B59: 4, 0x8DC8: 4, 0x8B5A: 4, 0x8B5B: 9, 0x8B5C: 16, 0x8B65: 6, 0x8B66: 8, 0x8B67: 6, 0x8B68: 12, 0x8B69: 8, 0x8B6A: 12 }[t] || 1, f = t === 0x1406 || t >= 0x8B50 && t <= 0x8B52 || t >= 0x8B5A && t <= 0x8B6A && ![0x8B5E, 0x8B5F, 0x8B60, 0x8B62].includes(t), u = t === 0x1405 || t >= 0x8DC6 && t <= 0x8DC8, b = t === 0x8B56 || t >= 0x8B57 && t <= 0x8B59, v = this.$ask(12, this.$id(p, 'Program'), l.$i, f ? 0 : u ? 2 : 1); if (!v) return null; const w = b ? v.slice(0, n).map((x) => !!x) : v.slice(0, n); return n === 1 ? w[0] : b ? w : new (f ? Float32Array : u ? Uint32Array : Int32Array)(w); }

      // ---- dokular ----
      activeTexture(t) { this.$unit = t - 0x84C0; this.$op(OPS.activeTexture, t); } bindTexture(t, o) { const i = this.$id(o, 'Texture'); if (i < 0) return; if (o) o.$seen = true; this.$tex.set(this.$unit + ':' + t, o || null); this.$op(OPS.bindTexture, t, i); }
      // Resim, çizim alanı ya da ImageData: { w, h, d: RGBA }
      $pic(s) { if (s instanceof ImageData) return { w: s.width, h: s.height, d: raw(s.data) }; if (!s || s.$kz === undefined) throw new TypeError('Resim bekleniyordu'); CTX.get(s)?.$_f(); const b = N.gl('pic', s.$kz); if (b === false) throw new DOMException('Resim başka siteden', 'SecurityError'); if (!b) return null; const v = new DataView(b); return { w: v.getUint32(0, true), h: v.getUint32(4, true), d: new Uint8Array(b, 8) }; }
      $up(sub, dim, t, level, inner, w, h, d, format, type, x, y, z, src, off) {
        const s = this.$ps, own = (s[0x9240] ? 1 : 0) | (s[0x9241] ? 2 : 0); let flags = own, data = EMPTY, how = [s[0xCF5], s[0xCF2] | 0, s[0x806E] | 0, s[0xCF4] | 0, s[0xCF3] | 0, s[0x806D] | 0];
        if (typeof src === 'number') { const b = this.$buf.get(0x88EC); if (!b) return void this.$bad(0x502); data = new Uint8Array(this.$ask(6, 0x88EC, src, b.$size - src) || 0); flags = 0; }
        else if (src === null || src === undefined) flags |= 8;
        else if (ArrayBuffer.isView(src)) data = part(src, off);
        else {
          const p = this.$pic(src); if (!p) return void this.$bad(0x501); flags |= 4; data = p.d; if (w === undefined) { w = p.w; h = p.h; } how = [1, 0, 0, 0, 0, 0];
          if (w !== p.w || h * d !== p.h) { if (w > p.w || h * d > p.h) return void this.$bad(0x502); data = new Uint8Array(w * h * d * 4); for (let r = 0; r < h * d; r++) data.set(p.d.subarray(r * p.w * 4, (r * p.w + w) * 4), r * w * 4); }
        }
        this.$data(215, [sub, dim, t, level, inner, w, h, d, format, type, x, y, z, flags, ...how], data);
      }
      texImage2D(t, l, i, ...a) { if (a.length <= 3) { const [f, k, s] = a; if (s) this.$up(0, 2, t, l, i, undefined, undefined, 1, f, k, 0, 0, 0, s); else throw new TypeError('Resim bekleniyordu'); } else { const [w, h, , f, k, s, o] = a; this.$up(0, 2, t, l, i, w, h, 1, f, k, 0, 0, 0, s, o); } }
      texSubImage2D(t, l, x, y, ...a) { if (a.length <= 3) { const [f, k, s] = a; this.$up(1, 2, t, l, 0, undefined, undefined, 1, f, k, x, y, 0, s); } else { const [w, h, f, k, s, o] = a; if (s === null || s === undefined) return void this.$bad(0x501); this.$up(1, 2, t, l, 0, w, h, 1, f, k, x, y, 0, s, o); } }
      compressedTexImage2D(t, l, f, w, h, b, d, off, n) { this.$data(216, [t, l, f, w, h, 0, 0, 0], part(d, off, n)); } compressedTexSubImage2D(t, l, x, y, w, h, f, d, off, n) { this.$data(216, [t, l, f, w, h, 1, x, y], part(d, off, n)); }
      getTexParameter(t, k) { const v = this.$ask(9, t, k); return k === 0x912F ? !!v : v; }
      isTexture(o) { return this.$is(o, 'Texture'); } $is(o, k) { return !!o && o instanceof C[k] && o.$c === this && !o.$dead && (o.$seen || k === 'Program' || k === 'Shader'); }

      // ---- çerçeveler ----
      bindFramebuffer(t, o) { const i = this.$id(o, 'Framebuffer'); if (i < 0) return; if (o) o.$seen = true; if (t !== 0x8CA8) this.$fb[0] = o || null; if (t !== 0x8CA9) this.$fb[1] = o || null; this.$op(203, t, i); }
      bindRenderbuffer(t, o) { const i = this.$id(o, 'Renderbuffer'); if (i < 0) return; if (o) o.$seen = true; this.$rb = o || null; this.$op(OPS.bindRenderbuffer, t, i); }
      framebufferTexture2D(t, a, x, o, l) { const i = this.$id(o, 'Texture'); if (i < 0) return; this.$put(t, a, o); this.$op(OPS.framebufferTexture2D, t, a, x, i, l); } framebufferRenderbuffer(t, a, x, o) { const i = this.$id(o, 'Renderbuffer'); if (i < 0) return; this.$put(t, a, o); this.$op(OPS.framebufferRenderbuffer, t, a, x, i); }
      $put(t, a, o) { const f = this.$fb[t === 0x8CA8 ? 1 : 0]; if (f) { if (!f.$on) Object.defineProperty(f, '$on', { value: new Map() }); f.$on.set(a, o || null); } }
      checkFramebufferStatus(t) { return this.$ask(4, t); } getRenderbufferParameter(t, k) { return this.$ask(10, t, k); }
      getFramebufferAttachmentParameter(t, a, k) { if (k === 0x8CD1) return this.$fb[t === 0x8CA8 ? 1 : 0]?.$on?.get(a) || null; return this.$ask(11, t, a, k); }
      readPixels(x, y, w, h, f, k, d, off = 0) {
        if (!(w >= 0 && h >= 0)) return void this.$bad(0x501); const b = this.$ask(5, x, y, w, h, f, k); if (!b) return; const s = new Uint8Array(b);
        if (typeof d === 'number') return void this.$data(206, [0x88EB, d], s); if (!d) return void this.$bad(0x501);
        const o = part(d, off), px = dot(f, k), al = this.$ps[0xD05], row = this.$ps[0xD02] | 0, step = Math.ceil((row || w) * px / al) * al, at = (this.$ps[0xD03] | 0) * step + (this.$ps[0xD04] | 0) * px;
        if (h && at + step * (h - 1) + w * px > o.length) return void this.$bad(0x502); if (step === w * px && !at) o.set(s); else for (let r = 0; r < h; r++) o.set(s.subarray(r * w * px, (r + 1) * w * px), at + r * step);
      }
      makeXRCompatible() { return Promise.reject(new DOMException('Desteklenmiyor', 'NotSupportedError')); }
    }

    // ---- yalnızca WebGL 2 ----
    const only = class {
      bindVertexArray(v) { const i = this.$id(v, 'VertexArrayObject'); if (i < 0) return; if (v) { v.$seen = true; if (!v.$at) { Object.defineProperty(v, '$at', { value: [] }); Object.defineProperty(v, '$el', { value: null, writable: true }); } } this.$vao = v || null; this.$op(204, i); }
      deleteVertexArray(v) { if (this.$del(v, 'VertexArrayObject') && this.$vao === v) this.$vao = null; } isVertexArray(v) { return this.$is(v, 'VertexArrayObject'); }
      vertexAttribIPointer(i, size, type, stride, off) { this.$ptr(i, size, type, false, stride, off, 1); } vertexAttribDivisor(i, d) { const a = (this.$vao || this.$zero).$at; a[i] = { ...a[i], div: d }; this.$op(211, i, d); }
      drawArraysInstanced(m, f, n, k) { if (!(k > 0)) return void (k < 0 && this.$bad(0x501)); this.$mark(); this.$op(212, m, f, n, k); } drawElementsInstanced(m, n, t, o, k) { if (!(k > 0)) return void (k < 0 && this.$bad(0x501)); this.$mark(); this.$op(213, m, n, t, o, k); } drawRangeElements(m, a, b, n, t, o) { this.drawElements(m, n, t, o); }
      copyBufferSubData(r, w, a, b, n) { this.$op(221, r, w, a, b, n); } getBufferSubData(t, at, d, off, n) { const o = part(d, off, n), b = this.$ask(6, t, at, o.length); if (b) o.set(new Uint8Array(b)); }
      bindBufferBase(t, i, o) { this.bindBufferRange(t, i, o, 0, -1); } bindBufferRange(t, i, o, off, n) { const k = this.$id(o, 'Buffer'); if (k < 0) return; if (o) o.$seen = true; this.$buf.set(t, o || null); this.$ranges.set(t + ':' + i, [o || null, off, n < 0 ? 0 : n]); this.$op(220, t, i, k, off, n); }
      getIndexedParameter(t, i) { const [k, n] = { 0x8A28: [0x8A11, 0], 0x8A29: [0x8A11, 1], 0x8A2A: [0x8A11, 2], 0x8C8F: [0x8C8E, 0], 0x8C84: [0x8C8E, 1], 0x8C85: [0x8C8E, 2] }[t] || []; return k ? (this.$ranges.get(k + ':' + i) || [null, 0, 0])[n] : this.$bad(0x500); }
      texImage3D(t, l, i, w, h, d, b, f, k, s, o) { this.$up(0, 3, t, l, i, w, h, d, f, k, 0, 0, 0, s, o); } texSubImage3D(t, l, x, y, z, w, h, d, f, k, s, o) { if (s === null || s === undefined) return void this.$bad(0x501); this.$up(1, 3, t, l, 0, w, h, d, f, k, x, y, z, s, o); }
      framebufferTextureLayer(t, a, o, l, n) { const i = this.$id(o, 'Texture'); if (i < 0) return; this.$put(t, a, o); this.$op(OPS.framebufferTextureLayer, t, a, i, l, n); }
      drawBuffers(l) { this.$op(217, l.length, ...l); } readBuffer(b) { this.$op(219, b); } blitFramebuffer(...a) { this.$mark(); this.$op(OPS.blitFramebuffer, ...a); } invalidateFramebuffer() {} invalidateSubFramebuffer() {}
      clearBufferfv(b, i, v, o = 0) { this.$mark(); this.$data(218, [0, b, i], raw(Float32Array.from(v).subarray(o))); } clearBufferiv(b, i, v, o = 0) { this.$mark(); this.$data(218, [1, b, i], raw(Int32Array.from(v).subarray(o))); } clearBufferuiv(b, i, v, o = 0) { this.$mark(); this.$data(218, [2, b, i], raw(Uint32Array.from(v).subarray(o))); }
      getInternalformatParameter(t, f, k) { return k === 0x80A9 ? new Int32Array(this.$ask(14, t, f) || []) : this.$bad(0x500); }
      compressedTexImage3D() { this.$bad(0x500); } compressedTexSubImage3D() { this.$bad(0x500); }
      getFragDataLocation(p, n) { const i = this.$id(p, 'Program'), d = utf.encode(n), w = new Uint32Array((d.length + 3) >> 2); raw(w).set(d); return this.$ask(16, i, d.length, ...w); }
      getUniformIndices(p, l) { const u = this.$of(p).u; return [...l].map((n) => { const i = u.findIndex((v) => v[0] === n || v[0] === n + '[0]'); return i < 0 ? 0xFFFFFFFF : i; }); }
      getActiveUniforms(p, l, k) { const u = this.$of(p).u, n = { 0x8A3A: 0, 0x8A3B: 1, 0x8A3C: 2, 0x8A3D: 3, 0x8A3E: 4 }[k]; return [...l].map((i) => { const v = u[i]; return !v ? null : k === 0x8A37 ? v[2] : k === 0x8A38 ? v[1] : n === 4 ? v[4][4] > 0 : v[4][n]; }); }
      getUniformBlockIndex(p, n) { const i = this.$of(p).b.findIndex((b) => b[0] === n); return i < 0 ? 0xFFFFFFFF : i; } getActiveUniformBlockName(p, i) { return this.$of(p).b[i]?.[0] ?? this.$bad(0x501); }
      getActiveUniformBlockParameter(p, i, k) { const b = this.$of(p).b[i]; if (!b) return this.$bad(0x501); return { 0x8A3F: b[1], 0x8A40: b[2], 0x8A42: b[3].length, 0x8A43: new Uint32Array(b[3]), 0x8A44: b[4], 0x8A46: b[5] }[k] ?? null; }
      uniformBlockBinding(p, i, n) { const k = this.$id(p, 'Program'); if (k > 0) { const b = this.$of(p).b[i]; if (b) b[1] = n; this.$op(OPS.uniformBlockBinding, k, i, n); } }
      transformFeedbackVaryings(p, l, m) { const i = this.$id(p, 'Program'); if (i <= 0) return; const w = []; for (const t of l) { const d = utf.encode(t), q = new Uint32Array((d.length + 3) >> 2); raw(q).set(d); w.push(d.length, ...q); } this.$op(222, i, m, l.length, ...w); } getTransformFeedbackVarying(p, i) { return this.$active(this.$of(p).x, i); }
      bindTransformFeedback(t, o) { const i = this.$id(o, 'TransformFeedback'); if (i < 0) return; if (o) o.$seen = true; this.$tf = o || null; this.$op(OPS.bindTransformFeedback, t, i); }
      createQuery() { return this.$new('Query'); } beginQuery(t, o) { const i = this.$id(o, 'Query'); if (i > 0) { o.$seen = true; this.$qs.set(t, o); this.$op(OPS.beginQuery, t, i); } } endQuery(t) { this.$qs.delete(t); this.$op(OPS.endQuery, t); } getQuery(t) { return this.$qs.get(t) || null; } getQueryParameter(o, k) { const v = this.$ask(8, this.$id(o, 'Query'), k); return k === 0x8867 ? !!v : v; }
      bindSampler(u, o) { const i = this.$id(o, 'Sampler'); if (i < 0) return; if (o) o.$seen = true; this.$smp.set(u, o || null); this.$op(OPS.bindSampler, u, i); } getSamplerParameter(o, k) { return this.$ask(13, this.$id(o, 'Sampler'), k); }
      // Listenin buraya kadarı çizildi sayılır: işaret, bir sonraki işte hazırdır
      fenceSync() { this.$run(); const s = thing('Sync', { $c: this, $dead: false, $seen: true, $done: false }); setTimeout(() => { s.$done = true; }, 0); return s; } deleteSync(s) { if (s) s.$dead = true; } isSync(s) { return this.$is(s, 'Sync'); } clientWaitSync(s, f, t) { return s.$done ? 0x911A : t > 0 ? 0x911C : 0x911B; } waitSync() {} getSyncParameter(s, k) { return { 0x9112: 0x9116, 0x9114: s.$done ? 0x9119 : 0x9118, 0x9113: 0x9117, 0x9115: 0 }[k] ?? null; }
    };
    const G2 = only.prototype;

    // Bağımsız değişkeni yalnızca sayı ve nesne olan çağrılar motor/gl'deki tablodan kurulur
    const OPS = {}, twos = /^(uniform[1-4]ui|blitF|renderbufferStorageM|framebufferTextureLayer|texStorage|copyTexSubImage3D|uniformBlock|vertexAttribI|beginQ|endQ|bindSampler|samplerP|\w*TransformFeedback|clearBufferfi)/, named = { clearDepthf: 'clearDepth', depthRangef: 'depthRange' }, names = Object.keys(KINDS);
    N.gl('table').split(';').slice(0, -1).forEach((r, op) => {
      let [n, s] = r.split(':'); n = n[0].toLowerCase() + n.slice(1); n = named[n] || n; OPS[n] = op; const to = twos.test(n) ? G2 : Base.prototype; if (n in to) return;
      const at = n.startsWith('uniform') && n !== 'uniformBlockBinding', len = s.length, draws = n === 'clearBufferfi';
      Object.defineProperty(to, n, { configurable: true, writable: true, enumerable: true, value: function (...a) {
        if (a.length < len) throw new TypeError(`${n}: ${len} değer bekleniyordu`);
        if (at && (a[0] = this.$loc(a[0])) < 0) return; if (draws) this.$mark();
        this.$room(len + 2); const U = this.$U, F = this.$F; for (let i = 0; i < len; i++) { const k = s[i]; if (k !== 'i' && k !== 'f' && k !== 'b') { const v = this.$id(a[i], names[LETTERS.indexOf(k)]); if (v < 0) return; a[i] = v; } }
        let p = this.$n; U[p++] = op; U[p++] = len; for (let i = 0; i < len; i++) { const k = s[i]; if (k === 'f') F[p++] = a[i]; else if (k === 'b') U[p++] = a[i] ? 1 : 0; else U[p++] = a[i]; } this.$n = p;
      } });
    });
    // Dizi alan değişkenler
    const many = (to, n, no, size, T, grid) => { Object.defineProperty(to, n, { configurable: true, writable: true, enumerable: true, value: function (l, ...a) {
      const i = this.$loc(l), turn = grid && a.shift() ? 1 : 0; let [v, off = 0, len = 0] = a; if (i < 0) return; if (!(v instanceof T)) v = T.from(v); if (off || len) v = v.subarray(off, len ? off + len : undefined); if (!v.length || v.length % size) return void this.$bad(0x501); this.$data(214, [no, i, turn], raw(v));
    } }); };
    for (let i = 1; i <= 4; i++) { many(Base.prototype, `uniform${i}fv`, i - 1, i, Float32Array); many(Base.prototype, `uniform${i}iv`, i + 3, i, Int32Array); many(G2, `uniform${i}uiv`, i + 7, i, Uint32Array); }
    [['2', 4], ['3', 9], ['4', 16], ['2x3', 6], ['3x2', 6], ['2x4', 8], ['4x2', 8], ['3x4', 12], ['4x3', 12]].forEach(([n, s], i) => many(i < 3 ? Base.prototype : G2, `uniformMatrix${n}fv`, i + 12, s, Float32Array, true));
    { const four = Base.prototype.vertexAttrib4f; for (let n = 1; n <= 4; n++) { const set = function (i, l) { const v = [0, 0, 0, 1]; for (let k = 0; k < n; k++) v[k] = +l[k]; this.$cur.set(i, new Float32Array(v)); four.call(this, i, ...v); }; tell(Base.prototype, { [`vertexAttrib${n}f`](i, ...v) { set.call(this, i, v); }, [`vertexAttrib${n}fv`](i, v) { set.call(this, i, v); } }); } }
    for (const [n, f] of [['i', 'vertexAttribI4i'], ['ui', 'vertexAttribI4ui']]) tell(G2, { [f + 'v'](i, v) { this[f](i, v[0], v[1], v[2], v[3]); } });
    for (const [k, to] of [['Buffer', 0], ['Texture', 0], ['Framebuffer', 0], ['Renderbuffer', 0], ['Program', 0], ['Shader', 0], ['Sampler', 1], ['TransformFeedback', 1], ['Query', 1], ['VertexArray', 1]]) {
      const P = to ? G2 : Base.prototype, K = k === 'VertexArray' ? 'VertexArrayObject' : k, put = (n, f) => { if (!Object.hasOwn(P, n)) tell(P, { [n]: f }); };
      put('create' + k, function () { return this.$new(K); }); put('is' + k, function (o) { return this.$is(o, K); });
      put('delete' + k, function (o) {
        if (!this.$del(o, K)) return; const drop = (m) => { for (const [a, b] of m) if (b === o) m.set(a, null); };
        if (K === 'Buffer') { drop(this.$buf); const v = this.$vao || this.$zero; if (v.$el === o) v.$el = null; for (const a of v.$at) if (a && a.buf === o) a.buf = null; } else if (K === 'Texture') drop(this.$tex); else if (K === 'Sampler') drop(this.$smp); else if (K === 'Renderbuffer' && this.$rb === o) this.$rb = null; else if (K === 'Framebuffer') this.$fb = this.$fb.map((f) => (f === o ? null : f)); else if (K === 'TransformFeedback' && this.$tf === o) this.$tf = null;
      });
    }

    const stamp = (F, o) => { for (const k in o) for (const x of [F, F.prototype]) Object.defineProperty(x, k, { value: o[k], enumerable: true }); };
    class WebGLRenderingContext extends Base {} class WebGL2RenderingContext extends Base {} for (const k of Object.getOwnPropertyNames(G2)) if (k !== 'constructor') Object.defineProperty(WebGL2RenderingContext.prototype, k, Object.getOwnPropertyDescriptor(G2, k));
    stamp(WebGLRenderingContext, ONE); stamp(WebGL2RenderingContext, ONE); stamp(WebGL2RenderingContext, TWO);
    for (const F of [WebGLRenderingContext, WebGL2RenderingContext]) Object.defineProperty(F.prototype, Symbol.toStringTag, { value: F.name, configurable: true });
    const WebGLContextEvent = evc('WebGLContextEvent', Event, { statusMessage: '' }); give({ WebGLRenderingContext, WebGL2RenderingContext, WebGLContextEvent });

    // Bilinen 3B simülasyonlar WebGL'i üç boyutlu kitaplıklarını yüklemeden önce de yoklar
    const solid = N.gl('solid'), flat = HTMLCanvasElement.prototype.getContext;
    HTMLCanvasElement.prototype.getContext = function (t, o) {
      t = String(t); const two = t === 'webgl2'; const old = CTX.get(this); if (!two && t !== 'webgl' && t !== 'experimental-webgl') return old instanceof Base ? null : flat.call(this, t, o);
      if (old) return old instanceof (two ? WebGL2RenderingContext : WebGLRenderingContext) ? old : null; if (!G.THREE && !solid) return flat.call(this, t, o);
      const on = (k, d) => (o && o[k] !== undefined ? !!o[k] : d), w = { alpha: on('alpha', true), antialias: on('antialias', true), depth: on('depth', true), desynchronized: false, failIfMajorPerformanceCaveat: on('failIfMajorPerformanceCaveat', false), powerPreference: o && o.powerPreference || 'default', premultipliedAlpha: on('premultipliedAlpha', true), preserveDrawingBuffer: on('preserveDrawingBuffer', false), stencil: on('stencil', false), xrCompatible: false };
      const v = N.gl('new', this.$kz, [two, w.alpha, w.depth, w.stencil, w.antialias, w.premultipliedAlpha, w.preserveDrawingBuffer].reduce((n, b, i) => n | (b ? 1 << i : 0), 0), this.width, this.height);
      // İşlemciyle çizildiği söylenmez (failIfMajorPerformanceCaveat): PhET o zaman hiç açılmıyor, yavaş çizim hatadan iyidir
      if (N.noisy()) N.log(v ? `WebGL açıldı ${v}` : 'WebGL AÇILAMADI'); if (!v) return flat.call(this, t, o);
      const c = new (two ? WebGL2RenderingContext : WebGLRenderingContext)(secret, this, two, w); c.$size = v.slice(0, 2); CTX.set(this, c); c.$op(OPS.viewport, 0, 0, v[0], v[1]); c.$op(OPS.scissor, 0, 0, v[0], v[1]); return c;
    };
  }
