// The pixel shader's names for the numbers it decodes, as `batches::keys::pixel_constants`
// makes them for the GL ES shader (a test keeps the two the same).
#define ALPHA_NEVER 1
#define ALPHA_LESS 2
#define ALPHA_EQUAL 3
#define ALPHA_LESS_OR_EQUAL 4
#define ALPHA_GREATER 5
#define ALPHA_NOT_EQUAL 6
#define ALPHA_GREATER_OR_EQUAL 7
#define MIXING_MODULATE 0
#define MIXING_TEXEL 1
#define MIXING_PRODUCT 4
#define FLAG_TEXTURED 1
#define FLAG_TEXTURE_HAS_ALPHA 2
#define FLAG_FOG 4
#define FLAG_SECOND 8
