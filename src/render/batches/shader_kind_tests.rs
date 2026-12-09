use super::*;

/// The scene's pixel shader for one pass, with `function`, `mixing` and `flags` as it reads
/// them (uniforms, or a kind's constants): the pixel's colour before the fog, whether the
/// fog is mixed in, or `None` for a pixel the alpha test discards.
fn shaded(
    (function, mixing, flags): (i32, i32, i32),
    reference: f32,
    colour: [f32; 4],
    texel: [f32; 4],
) -> Option<([f32; 4], bool)> {
    let mut c = colour;
    if flags & TEXTURED != 0 {
        c = match Mixing::of(mixing as u32) {
            Mixing::Texel => texel,
            Mixing::Product => [0, 1, 2, 3].map(|n| texel[n] * colour[n]),
            Mixing::Modulate => {
                let alpha = if flags & TEXTURE_HAS_ALPHA != 0 {
                    texel[3]
                } else {
                    colour[3]
                };
                [
                    texel[0] * colour[0],
                    texel[1] * colour[1],
                    texel[2] * colour[2],
                    alpha,
                ]
            }
        };
    }
    let passes = Comparison::of(function as u32).keeps(c[3], reference);
    (function == 0 || passes).then_some((c, flags & FOG != 0))
}

fn values(alpha_function: i32, mixing: i32, flags: i32) -> PixelValues {
    PixelValues {
        fog_colour: [0.0; 4],
        alpha_reference: 0.5,
        alpha_function,
        mixing,
        flags,
        window: [0.0; 4],
    }
}

#[test]
fn a_pass_made_for_its_kind_shades_as_one_that_reads_its_values() {
    let samples = [
        ([1.0, 0.5, 0.25, 1.0], [0.5, 0.5, 0.5, 0.0]),
        ([0.2, 0.4, 0.6, 0.5], [1.0, 0.75, 0.5, 0.5]),
        ([0.9, 0.1, 0.3, 0.25], [0.1, 0.2, 0.3, 1.0]),
        ([0.0, 1.0, 0.0, 0.75], [0.3, 0.3, 0.3, 0.25]),
    ];
    let mut kinds = std::collections::HashSet::new();
    for alpha_function in 0..10 {
        for mixing in 0..9 {
            for flags in 0..16 {
                let v = values(alpha_function, mixing, flags);
                let kind = PassKind::of(&v, false);
                kinds.insert(kind);
                let read = (alpha_function, mixing, flags);
                let made = (
                    i32::from(kind.alpha_code()),
                    i32::from(kind.mixing.code()),
                    kind.flags(),
                );
                for (colour, texel) in samples {
                    assert_eq!(
                        shaded(read, v.alpha_reference, colour, texel),
                        shaded(made, v.alpha_reference, colour, texel),
                        "{read:?} as {kind:?}"
                    );
                }
                // What the kind says a pass has is what the shader would use of it.
                assert_eq!(kind.textured, flags & TEXTURED != 0);
                assert_eq!(kind.fog, flags & FOG != 0);
            }
        }
    }
    // Far fewer programs than values: 8 tests, by fog or not, by 4 ways with a texture and one without.
    assert_eq!(kinds.len(), 8 * 2 * 5);
}

#[test]
fn a_test_that_keeps_every_pixel_is_no_test_in_the_kind() {
    let kind = PassKind::of(&values(5, 4, TEXTURED), true);
    assert_eq!(kind.alpha_test, None);
    assert_eq!(
        PassKind::of(&values(5, 4, TEXTURED), false).alpha_test,
        Some(Comparison::Greater)
    );
    // Comparisons the shader does not know keep every pixel too.
    assert_eq!(
        PassKind::of(&values(8, 4, TEXTURED), false).alpha_test,
        None
    );
    assert_eq!(
        PassKind::of(&values(0, 4, TEXTURED), false).alpha_test,
        None
    );
}

#[test]
fn a_batchs_kind_is_its_passes_kinds() {
    let mut batch = Batch {
        first_vertex: 0,
        vertices: 3,
        pipeline: PipelineKey {
            cull: Culling::Off,
            depth_function: Comparison::LessOrEqual,
            depth_write: true,
            blend: None,
            colour: true,
        },
        values: values(5, 4, TEXTURED | FOG),
        texture: Some(0),
        linear: true,
        clamp: false,
        mips: false,
        scissor: None,
        second: None,
        discard_free: true,
    };
    let first = PassKind {
        alpha_test: None,
        mixing: Mixing::Product,
        textured: true,
        texel_alpha: false,
        fog: true,
    };
    assert_eq!(
        ShaderKind::of(&batch),
        ShaderKind {
            first,
            second: None,
            first_blend: None,
            second_adds: false,
        }
    );
    // A second pass's test is kept whatever the first's is: only the first's is known to
    // keep every pixel.
    batch.second = Some(Second {
        values: values(5, 2, TEXTURED | TEXTURE_HAS_ALPHA),
        texture: Some(1),
        linear: true,
        clamp: false,
        mips: false,
        first_blend: None,
        blend: ShaderBlend::ByAlpha,
    });
    let second = PassKind {
        alpha_test: Some(Comparison::Greater),
        mixing: Mixing::Modulate,
        textured: true,
        texel_alpha: true,
        fog: false,
    };
    assert_eq!(
        ShaderKind::of(&batch),
        ShaderKind {
            first,
            second: Some(second),
            first_blend: None,
            second_adds: false,
        }
    );
    // A first pass the shader blends onto the target is a kind of its own.
    batch.second = batch.second.map(|second| Second {
        first_blend: Some(ShaderBlend::ByAlpha),
        ..second
    });
    assert_eq!(
        ShaderKind::of(&batch),
        ShaderKind {
            first,
            second: Some(second),
            first_blend: Some(ShaderBlend::ByAlpha),
            second_adds: false,
        }
    );
}

/// `defines` without the numbers' names every program starts with.
fn without_constants(defines: String) -> String {
    defines
        .strip_prefix(&pixel_constants())
        .expect("the names of the numbers come first")
        .to_string()
}

#[test]
fn the_shaders_names_for_numbers_are_the_enums_and_the_flags() {
    let constants = pixel_constants();
    for (name, number) in [
        ("ALPHA_NEVER", 1),
        ("ALPHA_GREATER", 5),
        ("ALPHA_GREATER_OR_EQUAL", 7),
        ("MIXING_MODULATE", 0),
        ("MIXING_TEXEL", 1),
        ("MIXING_PRODUCT", 4),
        ("FLAG_TEXTURED", TEXTURED),
        ("FLAG_TEXTURE_HAS_ALPHA", TEXTURE_HAS_ALPHA),
        ("FLAG_FOG", FOG),
        ("FLAG_SECOND", SECOND),
    ] {
        assert!(
            constants.contains(&format!("#define {name} {number}\n")),
            "{name}"
        );
    }
}

#[test]
fn a_kinds_defines_name_its_numbers_and_only_the_values_it_reads() {
    let first = PassKind::of(&values(5, 4, TEXTURED | TEXTURE_HAS_ALPHA | FOG), false);
    let alone = ShaderKind {
        first,
        second: None,
        first_blend: None,
        second_adds: false,
    };
    assert_eq!(
        without_constants(alone.defines()),
        "#define ALPHA_FUNCTION 5\n#define MIXING 4\n#define FLAGS 5\n\
         #define FIRST_TEXTURE\n#define FIRST_FOG\n"
    );
    let with_second = ShaderKind {
        first: PassKind::of(&values(0, 2, 0), false),
        second: Some(PassKind::of(
            &values(7, 2, TEXTURED | TEXTURE_HAS_ALPHA),
            false,
        )),
        first_blend: None,
        second_adds: false,
    };
    assert_eq!(
        without_constants(with_second.defines()),
        "#define ALPHA_FUNCTION 0\n#define MIXING 0\n#define FLAGS 8\n\
         #define NO_DISCARD\n#define SECOND\n#define SECOND_TEXTURE\n\
         #define ALPHA_FUNCTION2 7\n#define MIXING2 0\n#define FLAGS2 3\n"
    );
    // A first pass blended in the shader onto the target: it reads the target, by alpha or not.
    let by_alpha = ShaderKind {
        first_blend: Some(ShaderBlend::ByAlpha),
        ..with_second
    };
    let replacing = ShaderKind {
        first_blend: Some(ShaderBlend::Replace),
        ..with_second
    };
    let defines = |kind: ShaderKind| without_constants(kind.defines());
    assert!(defines(by_alpha).contains("#define FETCH_FIRST\n#define FIRST_BLEND_BY_ALPHA\n"));
    assert!(defines(replacing).contains("#define FETCH_FIRST\n"));
    assert!(!defines(replacing).contains("FIRST_BLEND_BY_ALPHA"));
    assert!(!defines(with_second).contains("FETCH_FIRST"));
    let adds = ShaderKind {
        second_adds: true,
        ..with_second
    };
    assert!(defines(adds).contains("#define SECOND_ADDS\n"));
    assert!(!defines(with_second).contains("SECOND_ADDS"));
}

#[test]
fn defines_go_after_the_version_line() {
    assert_eq!(
        with_defines(
            "#version 300 es\nvoid main() {}\n",
            "#define A\n#define B 1\n"
        ),
        "#version 300 es\n#define A\n#define B 1\nvoid main() {}\n"
    );
    assert_eq!(with_defines("no line end", "#define A\n"), "no line end");
}

#[test]
fn the_precompiled_shaders_names_are_the_gl_shaders() {
    // `scene.frag` includes the file; its compiled forms are made by tools/compile_shaders.sh.
    let file = include_str!("../shaders/pixel_names.glsl");
    let defines: String = file
        .lines()
        .filter(|line| !line.starts_with("//"))
        .map(|line| format!("{line}\n"))
        .collect();
    assert_eq!(defines, pixel_constants());
}
