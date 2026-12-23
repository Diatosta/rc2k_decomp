//! The editor's help window (F1): a list of topics on the left, the text of the topic chosen on the
//! right (short bullets, the keys in tables), then one topic for each mod mode.

use super::state::{Editor, SPEEDS};
use crate::platform::ffi::imgui::ui::{
    Condition, Key, StyleColor, TableColumnFlags, TableFlags, Ui,
};
use rc2k_core::stage_edit::commands::Cmd;
use rc2k_core::stage_edit::help_search;

/// One part of a topic's text.
enum Block {
    /// A small heading.
    Heading(&'static str),
    /// A sentence or two.
    Text(&'static str),
    /// Short points, one to a line.
    Bullets(&'static [&'static str]),
    /// Keys (or buttons) and what each does.
    Keys(&'static [(&'static str, &'static str)]),
}

/// A topic of the help: its name in the list and its text.
struct Topic {
    name: &'static str,
    blocks: &'static [Block],
}

/// The topics, in the order of a first session ("How to"), then the keys and the gamepad.
const TOPICS: [Topic; 28] = [
    Topic {
        name: "Fly",
        blocks: &[
            Block::Bullets(&[
                "W A S D fly, E goes up, Q down; Shift is four times faster.",
                "The keypad + and - change the speed (the Keys topic shows it).",
                "The mouse wheel moves the camera forward and back along the view.",
                "Hold the right mouse button and move the mouse to turn.",
                "C puts the camera behind the car.",
            ]),
            Block::Heading("Place the car"),
            Block::Bullets(&[
                "P enters place mode: a click on the ground or the road puts the car there, facing along the course; C then puts the camera behind it.",
                "P again or Escape leaves place mode.",
                "A click on no face, on a wall or fence or past the stage's limits is refused.",
                "The car stands on the slope, and C puts the camera behind it there. It is not saved: the next race starts on the start line.",
            ]),
        ],
    },
    Topic {
        name: "Views and pictures",
        blocks: &[
            Block::Bullets(&[
                "The keypad's 1 (front), 3 (right) and 7 (top) look along an axis with no perspective, as Blender's do. Ctrl with them is the opposite side (back, left, bottom).",
                "9 turns the view to the opposite side; 5 goes between perspective and orthographic.",
                "The view's name is at the top left. The shelf has buttons for a keyboard with no keypad.",
                "In an orthographic view the wheel zooms about the cursor, the middle button drags the picture and W A S D pan it.",
                "E and Q slide the slice of the stage that is drawn along the view.",
                "The right button turns the view (it is then a \"User\" view).",
                "Picking, boxes, the move handle and the corners work as they do in perspective.",
                "The sky behind the faces is drawn as the camera sees it, in perspective.",
            ]),
            Block::Heading("Reference pictures"),
            Block::Bullets(&[
                "The shelf's \"Reference pictures\" section lists the six sides (front, back, right, left, top, bottom), in any view, the view's own side first and open. Each takes a picture file (PNG, JPEG or PCX; a large one is shrunk to 4096 pixels): a map or a photograph to trace a road from.",
                "A picture lies on its side's plane and stays where it is in the course, so pictures can be lined up from the perspective view.",
                "Its fold-out sets its middle, its width in metres, its turn and its plane. Each is a drag box that also takes a typed number: drag to change live (Shift finer, Alt faster); click without moving, or Ctrl+click, to type.",
                "Its opacity is a slider.",
                "\"In front of the scene\" draws the picture over the scene, under the editor's windows.",
                "\"Behind the faces\" draws it at the far end of the view: the stage's faces hide it, and it is seen where no face is. With the wireframe (Z) on it is seen between the lines.",
                "\"Also in perspective\" lays it on its plane (\"Plane at\") in the perspective views, hidden by the faces before it.",
                "The opacity counts in all of them.",
                "The pictures are saved with the edits (Ctrl+S): a file beside the stage's edit list, or the mod's own document of the mode. The picture files are not copied: a path inside the mod's folder is kept relative to it.",
            ]),
        ],
    },
    Topic {
        name: "The whole stage",
        blocks: &[Block::Bullets(&[
            "M (or the button) shows every face of the stage at once from above, with no draw distance.",
            "Drag to pan, the wheel zooms, the right button turns and tilts.",
            "R fits the stage again; M goes back to the camera.",
            "Editing waits for the camera.",
        ])],
    },
    Topic {
        name: "The windows",
        blocks: &[Block::Bullets(&[
            "The tool shelf on the left (T hides and shows it) has the tools, each with its key (1 Move, 2 New face, 3 New object, 4 Lines, 5 Sculpt), the edits, the view switches, and the mod to save into.",
            "The Item panel on the right (N) keeps the same rows at its top whatever is chosen, so no button slips from under the mouse: the build status (with the Lines tool, or in a mode whose course a program builds: up to date, changed and not applied, building with how far it is, failed with the reason, or, for a line just begun, Click the ground for the next point; a long text is cut with dots and is whole in its hover), what is chosen, the stage (with the unsaved mark), the tool's action row (Delete and Hide, Make the face, Apply and Delete the line, the Objects window, the stroke), and the tool's own row (Pick: faces or corners; New line: Road, Wall, Poles, Stream; the tool's short hint). Under them the tool's options, the selection's coordinates, the picked face's properties, the textures and the stage scroll; what comes and goes (a new road's junction offer, a line's attachments and joins, the build warnings) is at the panel's foot.",
            "In the Item panel the coordinates can be typed in place: a corner's x, y, z; for several corners their centre, and a change moves them all.",
            "The bar at the bottom says what was done or why it was refused, and the keys of the tool that is up.",
            "F1 (or the Help button) opens this window.",
            "Drag a window by its title to move it; the places are remembered.",
        ])],
    },
    Topic {
        name: "Pick",
        blocks: &[Block::Bullets(&[
            "Click a face: the Item panel (N) says what it is (type, texture, surface).",
            "A click without Shift or Ctrl picks that one item and lets go of the others.",
            "Shift+click adds to the selection.",
            "Ctrl+click picks a row: with a face (or, picking corners, a corner) picked, it picks every face (corner) on the shortest way to the one clicked over shared edges; Shift+Ctrl+click adds the row to the picks.",
            "A drag draws a box that chooses every face (or corner) inside it that is not hidden behind others (Shift+drag adds, Ctrl+drag lets go).",
            "Alt+click again at the same place picks the next face under the cursor (with Shift, it swaps only the face it leaves).",
            "Tab switches between picking faces and corners; picking corners, Delete deletes the faces whose corners are all picked (a box round a sign takes its faces; a ground face with only some corners picked stays, and the status line says when no face has all its corners picked).",
            "In the outliner, Ctrl+click adds a face or an object to the picks (or lets it go).",
        ])],
    },
    Topic {
        name: "Delete",
        blocks: &[Block::Bullets(&[
            "With a face picked press Del (or the button) to delete it, again to put it back.",
            "Objects deleted show when the stage is loaded again.",
        ])],
    },
    Topic {
        name: "Move",
        blocks: &[Block::Bullets(&[
            "Drag an axis of the handle.",
            "Or press G: the selection follows the mouse (also one behind the view: the mouse's motion moves it); X, Y or Z locks an axis, and a number typed then is the distance in metres along it (Backspace edits); a click or Enter keeps it.",
            "Or type a coordinate in the Item panel.",
            "Tab switches between moving the selected faces and one corner (click a corner to choose it).",
        ])],
    },
    Topic {
        name: "Faces: knife, extrude, duplicate",
        blocks: &[
            Block::Heading("Pick and grab"),
            Block::Bullets(&[
                "Pick faces or corners (Tab) switches between picking faces and corners. With corners picked, Extrude an edge, Merge corners and the Move tool work on the corners.",
                "Delete (Del) deletes the picked faces; pressed again it puts them back.",
                "Select nothing (Alt+A) lets go of everything picked. Hide (H) hides the picked faces in the view only; Show hidden (Alt+H) shows them again.",
                "Grab with the mouse (G): the picked faces follow the mouse. A click or Enter keeps the move; Escape or a right click cancels.",
                "While grabbing, X, Y or Z locks the move to that axis; the same key again, or Shift with it, locks it to the plane without it. A typed number is the exact distance in metres.",
                "In the Lines tool G grabs the chosen points.",
                "Turn or scale (R): the picked faces or corners turn about their middle (the centre of the box of their corners, marked with a yellow ring) with the mouse, about the upright axis; X, Y or Z turns about that axis instead.",
                "S scales them (along every axis; then X, Y or Z along that one, the same key again along all). A typed number is the degrees or the factor exactly, Shift and the wheel step it (15 degrees, a tenth), a click or Enter keeps it as one undo step, Escape or a right click gives it back.",
                "Corners shared with faces not picked go along, and objects among the picked faces go to their new places standing as they stood; objects alone are turned in their own stance (New objects).",
                "In a mod's mode that builds the course (the join editor) a marker that is neither a drawn face nor an object is left out, and the status line says how many.",
            ]),
            Block::Heading("Cut, extend, copy and join"),
            Block::Bullets(&[
                "Knife (Shift+K): click the two ends of a line over the view, or drag it. The selected faces the line crosses are cut in two along it (with nothing selected, the faces under the line), into the simplest pieces: a quad cut from edge to edge is two quads, the light, opacity and picture mixed along the edges.",
                "A face that is not flat, or whose picture does not lie evenly on it, is cut as its two triangles so that it looks as it did; the Move tool's option Knife: keep the exact look cuts every face so. The faces beside get the new corners too (no crack), and the pieces are picked afterwards.",
                "Escape or a right click puts the knife down.",
                "Extrude an edge (Ctrl+E): with one face picked, a new face is carried on beyond its edge nearest the mouse. Picking corners, it is the edge between the two corners picked.",
                "The new face has the face's picture, light and switches. The mouse places its far edge: a click or Enter lays it, Escape lays it straight on.",
                "Use it for the next fence panel beside a fence, or the next strip of ground.",
                "Duplicate faces (Ctrl+D): copies of the picked faces follow the mouse; a click or Enter lays them, Escape lays them where the faces are.",
                "Split faces off (Y): the picked faces get points of their own where they meet faces not picked, so moving them leaves those where they are (a tree wall welded to a fence can be moved back from it). Y also locks the y axis during a grab.",
                "Merge corners (Ctrl+J) merges the picked corners into one (a menu: at the first, the last or the middle); Merge in pairs (Ctrl+Shift+J) merges two rows of picked corners in pairs.",
                "Collapse the faces (in the palette, Ctrl+Space) collapses the shorter edges of a strip of picked faces.",
                "Each of these is one step of undo, and what was made is picked afterwards.",
            ]),
        ],
    },
    Topic {
        name: "Paint and the eyedropper",
        blocks: &[Block::Bullets(&[
            "Eyedropper (hold I): click a face to take its whole look: picture, how it lies, the corner lights, the switches.",
            "The Paint and eyedropper window lists the look with a tick for each part to give: picture, lay, light, switches.",
            "Then a plain click on a face gives it the ticked parts. Escape puts the eyedropper down, so that clicks pick again.",
            "Paint mode (hold X): press the left button over the course and sweep. A ring shows the brush, and the faces it touches are lit.",
            "The wheel sets the brush's radius while X is held, down to 1 cm and then the face-only brush, which covers the face under the mouse alone.",
            "A stroke gives the picture chosen in the Textures window, the taken look, a step lighter or darker, or one set light.",
            "Nothing changes until the button is let go; the whole sweep is then one step of undo. The right button or Escape gives a stroke up.",
            "X and I are also the grab's axis keys: while a grab goes on they only lock it.",
        ])],
    },
    Topic {
        name: "Sculpt the ground",
        blocks: &[
            Block::Text(
                "The Sculpt tool (key 5, the shelf's Sculpt) raises and lowers the ground within a circle, as Blender's proportional editing does.",
            ),
            Block::Text(
                "It works on the ground of any stage: the points of the ground move (the hills and banks beyond the course's edge too, unless \"Include the ground beyond the course\" is off), and the objects standing on it rise and fall with the ground face they stand on.",
            ),
            Block::Text(
                "The road, the walls and the fences stay unless the tool's switches \"Include the road\" and \"Include walls and fences\" are on.",
            ),
            Block::Bullets(&[
                "A ring on the ground under the mouse shows the radius; the white dots are the points that will move, the bigger the more. The wheel sets the radius, Shift and the wheel in finer steps; Ctrl and the wheel moves the camera as usual.",
                "Drag up / down: press on the ground and drag the mouse up to raise the ground in the circle, down to lower it. The height reached is shown beside the ring.",
                "Brush: hold the left button over the ground to raise it, Ctrl and the left button to lower it; move the mouse to sweep the circle along.",
                "Flatten: hold the left button and sweep: the ground is levelled to the height first clicked, or to a height typed in the panel.",
                "The curve says how much of the stroke a point takes by its distance from the middle: Smooth (a rounded hill), Sphere (a dome), Sharp (a peak) or Linear (a cone). Strength scales the stroke.",
                "A stroke is one step: Ctrl+Z takes it back, Ctrl+Y puts it back. The right button or Escape gives a stroke up while it is held.",
                "The points are saved with the stage's edits like any moved point. In a stage made with a road line, sculpt after Apply: a later Apply of the road line lays the new ground over what was sculpted, carrying the ground's height with it.",
            ]),
            Block::Heading("Bumps"),
            Block::Text(
                "The Bumps stroke lays bumps over the ground: rolling land, mounds or hollows, from a noise that the same settings and seed make the same on every machine. They show at once, before they are applied, and follow every change of the settings while they show.",
            ),
            Block::Bullets(&[
                "Where: Box, Outline, Brush or Along a road.",
                "Box: press on the ground and drag.",
                "Outline: click each corner; click the first again or press Enter to close it.",
                "Brush: hold the left button and sweep; more strokes add to it.",
                "Along a road: click a road, or Every road. It is a band From and To metres beyond the edge of what the road lays, on one side or both.",
                "Height: the most a place rises or falls. Size: about the width of a bump. Detail: layers of smaller bumps on the first. Seed: another seed, other bumps (Next seed). Shape: rolling (up and down), mounds (up only) or hollows (down only).",
                "Edge: the bumps rise from nothing at the border of the box, the outline or the band over this many metres, so there is no step. Keep clear of the roads: they come down to nothing at the edge of what the roads lay.",
                "The road, its verges and sidewalks, walls and fences never move; nor does the ground's edge they share, so the land stays joined to them. Objects rise and fall with the ground they stand on.",
                "Enter (or Apply bumps) makes them one step of undo. Escape, the right button or Drop drops them.",
                "Bumps smaller than about twice the spacing of the ground's points do not show: the points move, nothing is added between them.",
                "On a stage made with a road line, the main road's Land face size (Line tab) lays the land finer, down to 1 m: Apply the road line again, then bump.",
                "In a stage made with a road line, bump after Apply: a later Apply carries the bumps to the ground it lays again, as it carries sculpted ground.",
            ]),
        ],
    },
    Topic {
        name: "Add a face or a wall",
        blocks: &[
            Block::Heading("New face"),
            Block::Bullets(&[
                "1. Pick the New face tool (2).",
                "2. Choose a texture (click one in the Textures window, or copy the picked face's look).",
                "3. Click the ground for each corner round the edge. Over empty space (a hole, the sky) a corner lands on a corner or an edge a few pixels from the mouse, else on the plane of the three corners picked (with fewer, the level of the last one); a ring marks where it would land before the click.",
                "4. Click the first corner again to close the face (or press Enter or Make the face); three corners make a triangle.",
            ]),
            Block::Heading("A wall"),
            Block::Bullets(&[
                "Walls are lines: pick the Lines tool (4), start a wall line with a click on the ground and click point after point; Fence, Wall, Stands and Tree wall set its size and make, Apply (Enter) builds it.",
                "Thickness 0 is a thin wall. Above 0 it is a solid block that many metres thick, with a top and closed ends.",
                "Stands puts a block across the line, or to its left or right. Sides and Top are its two pictures.",
                "Layers pile more heights and pictures on the first.",
                "A thin wall can be One side only, as the game's walls are: one face, seen from the right of the way the line runs, or from the left with Face the other way.",
                "Select a wall's face (Move tool) and press Take the look of the picked faces to copy a tree wall's layers and pictures. Select faces and press Wall line from the picked faces to start a wall line through their corners (a wall's faces: along its foot, with the wall's look).",
            ]),
            Block::Heading("Good to know"),
            Block::Bullets(&[
                "In the New face tool a drag draws a box that chooses faces (the first lends its lights); only clicks add corners, as their order is the shape.",
                "The status line at the bottom says what each click did, or why it was refused.",
                "Undo (Ctrl+Z) deletes a new face whole.",
            ]),
        ],
    },
    Topic {
        name: "New objects",
        blocks: &[
            Block::Text(
                "The Objects window lists the objects of every stage of the game, each with a picture of its model and its kind or name. It is docked under the view like the Textures window; the Objects button of the shelf's Stage and mod group, or the Item panel's button, opens and closes it.",
            ),
            Block::Text(
                "It has a filter and the tabs This stage's, All, Trees, Buildings, Signs, People and Others. Right-click an object the stage has and the camera flies to one.",
            ),
            Block::Text(
                "The objects the game's files could not give are named once in the Messages window. Choose one and click the ground: it stands on the face under the click, and a ghost of it follows the mouse before the click.",
            ),
            Block::Text(
                "An object of a kind the stage has not takes a free slot of the stage's table of objects; with none free the tool says so.",
            ),
            Block::Text(
                "With the Move tool a click picks an object of the course (a stage's own or one put) where its model is drawn: as it stands, from the side the race draws; one that turns to the eye, as it is turned to the view.",
            ),
            Block::Text(
                "The object a click would pick is outlined in yellow under the cursor. Alt+click goes to what is behind.",
            ),
            Block::Text(
                "G and Delete move and delete it, R and Shift + wheel turn it, R then X or Z tips it, R then S sizes it (or the Item panel's Lean, Lean heading and Size sliders), each one step of undo. The race draws an object and hits it as it stands: leant and sized.",
            ),
            Block::Keys(&[
                (
                    "R, then the mouse",
                    "turns the object (half a degree a pixel)",
                ),
                (
                    "R, then X or Z",
                    "tips the object about that level axis of the course instead (Y or R turns it again); the mouse and the wheel tip it more, a typed number sets the tip about that axis (the other tip stays); a tip of an object that leans already is made exactly, its turn taking up what one lean cannot",
                ),
                (
                    "R, then S",
                    "sizes the object instead (the mouse, or type how many times the model: 1.5); an object has one size, so X or Z then do not tip it (R turns it again); the camera does not fly while R is on",
                ),
                (
                    "Digits, minus, point",
                    "while R is on: type the turn (Y) or the tip about the axis (X, Z) in degrees, or the size (S) in times the model; always the value itself, not a change",
                ),
                ("Enter or click", "keeps the change"),
                ("Escape or right click", "gives the change back"),
                (
                    "Shift + wheel",
                    "turns the object (or the objects selected) 15 degrees a notch; while R is on, steps what it changes (15 degrees, or a sixteenth of the model)",
                ),
            ]),
        ],
    },
    Topic {
        name: "Lines",
        blocks: &[
            Block::Text(
                "Lay a line of points on the ground and build a wall (a fence, a wall, stands or a tree wall), a row of objects or a stream along it.",
            ),
            Block::Text(
                "Nothing is built until Apply. It replaces what the line made before (one undo step) and keeps faces you edited by hand, flagged red.",
            ),
            Block::Text(
                "A solid wall is made of the ground's own faces, so that the car meets it:",
            ),
            Block::Bullets(&[
                "With \"Snap to the ground's corners\" each point goes to the nearest corner and the wall follows the ground's edges between points, inside a corridor of the Reach each side of the line. Nothing is cut. A stretch with no edges there is ringed in red and refused. A point with no corner within the Reach is laid where it is, told once. A new wall's Reach on a stage made here is its land's face size, 16 m.",
                "With Snap off the line cuts the ground faces it crosses.",
            ]),
            Block::Text(
                "A point of a snapping wall can be left free (untick \"Snap this point\" in the Point tab, or Alt+click to place it): it stays where it is put and the stretches to and from it are laid as with Snap off.",
            ),
            Block::Text(
                "Attach the start (or the end) to Wall line N's end, at the foot of the Item panel with a wall's first or last point chosen: the end stands exactly where that wall's end stands and follows it, also when that wall is tied to a road and stops at a junction's opening. Offered within 12 m; Detach lets it go.",
            ),
            Block::Bullets(&[
                "The Item panel's \"New line: Road | Wall | Poles | Stream\" buttons start a new line: the one pressed lets go of the chosen line and stays pressed until the next click places the new line's first point, wherever it lands (beside a road too, so a new road starts there instead of making the chosen one longer); Escape lets go of it. With a line chosen a click on the ground adds to that line. A stream is a channel cut into the ground along the line and laid with water; where it meets a road the road needs a ford.",
                "A new road started within 30 m of a point of another road offers that point's junction (T, Fork, Crossroads) at the foot of the Item panel, as the Point tab's junction palette does: pressing one places it there instead of the new road, its side road on the side you clicked.",
                "A click on any line's point or curve, or its row in the outliner (F4), chooses that line.",
                "Walls and presets, and the road with its bends, junctions and fords, have topics of their own.",
                "The status bar's right end tells the height under the mouse in every tool, and a chosen road point's height and width.",
            ]),
            Block::Keys(&[
                (
                    "Click the ground",
                    "adds a point to the line being edited (the first click starts a line)",
                ),
                ("Click the curve", "puts a point into the line there"),
                (
                    "Drag a point",
                    "moves it (Shift+click chooses several, a drag over empty ground is a box)",
                ),
                (
                    "G",
                    "grabs the chosen points, which follow the mouse over the ground. X, Y, Z lock the move to that axis (the same key again, or Shift+key: the plane without it); a typed number is the distance in metres; Ctrl rounds to the step. Click or Enter keeps it, Escape or a right click cancels. Y sets the points' fixed height, so it raises or lowers a road",
                ),
                ("Del", "deletes the chosen points"),
                ("Enter", "applies the line (builds its faces)"),
                (
                    "Escape",
                    "lets go: the drag, the points, the line, then the tool",
                ),
            ]),
        ],
    },
    Topic {
        name: "Lines: walls and presets",
        blocks: &[
            Block::Heading("A wall line"),
            Block::Text(
                "The Wall tab shows the whole wall as one picture: its columns side by side, its layers on top of each other, the repeats dimmed. Click a picture in it to choose it: the texture, Turn, Mirror, the Column and Layer buttons and the height under it are about the one chosen.",
            ),
            Block::Text(
                "A wall's picture is chosen like a face's: click a texture in the Textures window, or press the picture's \"Pick...\" button and then click one (the number field is the other way). The buttons Fence, Wall, Stands and Tree wall set the wall's size and make (Tree wall takes its layers from the Trees list).",
            ),
            Block::Text(
                "A wall with a Thickness above 0 is a solid block: Stands puts it centred on the line or to its left or right, and Sides and Top are two pictures, each chosen with its own \"Pick...\" button.",
            ),
            Block::Text(
                "\"Wall line from the picked faces\" starts a wall line through the corners, at the foot, of the faces selected (a wall's faces: its points on the foot in order, with the wall's picture, height and layers taken at once).",
            ),
            Block::Bullets(&[
                "A preset is the whole look of a wall: the layers' heights and the pictures along the wall (its columns), how each picture lies, the post spacing, the thickness and whether the car meets it. A picture the stage lacks is added to the stage.",
                "The Wall presets section lists the ready-made ones in groups and, under Yours, the player's own; a click sets the wall line to it. Rename and Delete are beside each of yours.",
                "From the game's stages lists the walls of the game's own stages, read from your install the first time the list is shown. They are kept in var/rc2k_game_walls.toml until the game's files change.",
                "They are listed by region, then by stage (a header with its count of looks, closed at first). Each kind of wall along the road is shown as it repeats, with what it is of and its height; those that line the most of the stage come first, and walls that look the same are one look.",
                "Hover a look for its whole name and what differs from the stage's wall: its heights, the sides it is drawn from, crowns the game leaves off some pieces, a few pictures mixed. Kinds no wall line can make are counted under the stage, with why.",
                "Read this stage's walls lists the walls along the road of the stage being edited, a mod's stage too.",
                "Save as a new preset: name it, then From this wall keeps the wall line's settings as they are now, with the pattern; From picked faces takes them from the wall's faces picked with the Move tool (one stack of faces, or up to four stacks side by side along the wall for a pattern).",
                "Your presets are kept in a file of their own, apart from any stage.",
            ]),
            Block::Heading("Tied to a road"),
            Block::Text(
                "In a stage made with New stage, a wall or a row of poles can be tied to a road line. Its points are then worked out from the road.",
            ),
            Block::Bullets(&[
                "\"Along the road\" sets the road, its side or both sides, the stretch of road or the whole road, and the distance from its edge (from its sidewalk's outer edge where it has one).",
                "A road line's right-click menu has \"Wall along this road\": a new wall tied along all of it, on the side clicked.",
                "Three green circles on the road drag the start, the end and the distance, each with its metres; the line's own points near an end drag that end, and G takes the end nearer the mouse. Go to puts the camera at an end.",
                "Right-click a tied line, or its road while the line is chosen: \"Start the line here\" or \"End the line here\". An end put in a junction's opening goes to its nearer edge.",
                "When the road is applied again the line is made again along it: moved sideways or up, the wall goes with it.",
                "The line is cut where another road leaves its road on its side and at a ford: it stops where the corner begins to turn, or goes round the corners when that is ticked.",
                "Untie lets the points stay where they are, as a line of its own.",
            ]),
        ],
    },
    Topic {
        name: "Lines: roads and junctions",
        blocks: &[
            Block::Heading("The road line"),
            Block::Text(
                "In a stage made with New stage, \"the road\" starts the road line. Apply makes the whole stage again around it: road, verges, ground, route, replay cameras and map.",
            ),
            Block::Bullets(&[
                "The replay cameras stand on the ground, off walls, and see their checkpoints.",
                "What you did by hand is kept: objects, replay cameras, faces, looks, removed faces. What cannot be placed is listed in red.",
                "The other lines (walls, poles, streams) are built again in the order they were last built. A line that no longer builds stays a line and is named in red.",
            ]),
            Block::Text(
                "It is one step: Ctrl+Z takes it back, and further Ctrl+Z undo the edits made before it one by one (Save keeps it).",
            ),
            Block::Heading("Heights"),
            Block::Text(
                "A road line's points can fix heights: type a Fixed height in the Item panel, or hold Alt or Ctrl and drag a chosen point up or down.",
            ),
            Block::Text(
                "The road climbs smoothly through them at any grade and is level at each. Only a vertical step is refused. The first and last points are at the flat ground unless fixed.",
            ),
            Block::Text("Clear height lets go of the chosen points' fixed heights."),
            Block::Heading("Bends and square corners"),
            Block::Text(
                "Choose a point and type or drag a Bend radius to make a corner: the road runs straight, round an arc of that radius, and straight on. The least radius is the half width plus 1 m.",
            ),
            Block::Text(
                "Inside a tight bend the verge and the ground end where those of the two legs meet. In a hairpin the two legs' ground meets halfway between them, and the holes left inside the bend are laid with ground.",
            ),
            Block::Text(
                "A square junction corner is laid as a T, not a curve: the road runs straight to the point and meets there with a square outer corner (the route alone takes a small arc, so cars can drive it). The bend radius rule does not apply at such a point.",
            ),
            Block::Text(
                "The kerb radius rounds the corner's inside (0 for none); on the first point of a side road it rounds the corners at the side road's mouth. Two side roads starting at one point, one each side, make a crossroads, and so does a road drawn across another.",
            ),
            Block::Text("Every wedge between two roads at the point needs at least 40 degrees."),
            Block::Heading("The box at the chosen point"),
            Block::Text(
                "Choose one point of a road line: a small label beside it in the view says its box is there (F2 opens it, or the Point box button of the Point tab) and the box follows the point.",
            ),
            Block::Text(
                "It holds the point's Height, its Bend radius (or, at a square corner or a side road's first point, its Kerb radius) and the Road width from there on (typing a width starts a section at the point).",
            ),
            Block::Text(
                "Each is a slider that also takes a typed number: drag it, or Ctrl+click it (Tab reaches it too) and type, then press Tab for the next one or Enter to set it (a drag is set when let go); Escape gives the typing up; F2 puts the cursor in the first field.",
            ),
            Block::Text(
                "Values are kept to what the road can have, as in the Item panel, whose fields stay. The box stands across the road from the point, away from the road ahead, and stays clear of the panels; a refusal is told in the status line and ringed in the view, not in the box.",
            ),
            Block::Text(
                "The x folds the box back into its label; the folded label takes no clicks, so a click on it is a click on the road under it.",
            ),
            Block::Heading("The Junctions row"),
            Block::Text(
                "The Junctions row of the Item panel's Point tab (a fold-out: the Point tab shows with a point chosen) has a T, a Fork, a Crossroads and a Square corner: choose one point between the road's ends and press one, and it is placed there in one step (Ctrl+Z takes it back).",
            ),
            Block::Text(
                "Left and Right are the sides as you drive along the line from its point 1 towards its last point: while the row is open, arrows on the road at the chosen point show that way (green) and the chosen side (orange).",
            ),
            Block::Text(
                "A T on a straight road starts a side road on the chosen side; on a road that turns at the point the point becomes a square corner and the side road goes straight on.",
            ),
            Block::Text(
                "A Fork starts a side road at a shallow angle on the chosen side, also on a road that turns (less on the inside of the turn than on the outside).",
            ),
            Block::Text(
                "A Crossroads starts side roads on both sides of the road. (A bend is set with the Bend radius field.) A side road starts with a length of 40 m: its far end point is chosen, drag it where the road should go. The kerb radius field is the radius of the corners.",
            ),
            Block::Text(
                "A button that cannot be used is greyed and its hover says why: a wedge between two roads under 40 degrees, a road that turns too much for a crossroads or a fork, another road at the point already.",
            ),
            Block::Text(
                "What only the builder can tell (a point too near the junction) shows in red at the point, with the preview.",
            ),
            Block::Text(
                "Start a side road here and the Square junction corner box in the Item panel do the same, one by one.",
            ),
            Block::Heading("Tabs of the Item panel"),
            Block::Text(
                "A line being edited has tabs under the Apply row, each scrolling on its own.",
            ),
            Block::Text("A road line has these tabs:"),
            Block::Keys(&[
                (
                    "Point",
                    "the chosen points: bend, corner, split, height, reach, a side road, the Junctions row, the buttons that start a section or make a ford. At the line's first or last point also the end's Kerb radius and Junction blend",
                ),
                (
                    "Section",
                    "every look of the road: the section that starts at the chosen point (section 1 is always at point 1), or the list of the sections",
                ),
                (
                    "Line",
                    "what is the whole line's: the main road, its ends, splits, gates and the land's face size; the tool's options",
                ),
                ("Ford", "only where a ford is"),
            ]),
            Block::Text(
                "A wall line has the tabs Point, Look (the presets), Wall (the wall's settings by hand) and Along the road. A line of poles has Point, Poles and Along the road.",
            ),
            Block::Text(
                "The tab chosen is kept for the kind of line. A tab the chosen point does not have is left for the first one, and comes back when the point has it again.",
            ),
            Block::Heading("Sections"),
            Block::Text(
                "Every road line has a first section, at point 1, holding its looks: the Section tab shows it with point 1 chosen (it cannot be deleted).",
            ),
            Block::Text(
                "Choose one point and \"Start a section here\": from there until the next section the road has its own looks, widths and sidewalks (none, left, right or both, with a kerb height, a width and a picture).",
            ),
            Block::Text(
                "The widths ease in over a short run, the pictures change at the point, and a kerb starts and ends with a ramp.",
            ),
            Block::Text(
                "A section also sets the width of the flat ground each side of the verge (0 to 48 m, 0 none), the land beyond each side's verge (below) and the sidewalk's picture and the kerb's own picture (new sidewalks start with Port Soderick's).",
            ),
            Block::Text(
                "A section after the first also has Blend into this section, for where it gives the road, its verge or its sidewalk another picture than the section before (tarmac to gravel, say).",
            ),
            Block::Text(
                "Apply then lays the new picture over the faces before the section's start, with more of it at each cut across the road and all of it where the section starts. The Blend length is how many metres that takes, no further back than the section before starts.",
            ),
            Block::Text(
                "A face that already has a picture over its own keeps it. Each section has its own, so one change can fade and the next cut; section 1 has nothing before it, so its box is greyed.",
            ),
            Block::Heading("Side roads and junctions"),
            Block::Text(
                "\"Start a side road here\" on a chosen point starts a secondary road there (on the bend's arc at a bend), its first point attached to the point (it follows the point and takes the road's height there; the side road runs level from it until a point of it fixes a height).",
            ),
            Block::Text(
                "A click on any line's point or curve, or its row in the outliner (F4), chooses that line.",
            ),
            Block::Text(
                "Before Apply a see-through preview of the road, its kerbs, sidewalks and ground is drawn (the Preview switch in the panel); when the road cannot be made as it is the preview keeps the last road that could and the panel says why.",
            ),
            Block::Text(
                "A stage has one main road (the first road line: the route, cameras and map are its) and any number of secondary roads with no route. \"Make this the main road\" changes the main one.",
            ),
            Block::Text(
                "Where a road ends on, meets or crosses another road a junction is made, with no step or seam, at any height and grade. Kerbs and sidewalks go round its corners.",
            ),
            Block::Heading("The land beside the road"),
            Block::Text("The land beside every road is one surface with the roads."),
            Block::Text(
                "Right and left in a section (the ground, the land, the sidewalks) are the sides of a driver going along the line from point 1 towards its last point: the side the orange Right arrow of the Point box's junction row points to. Walls tied to a road and the road bumps of the Sculpt tool count their sides the same way.",
            ),
            Block::Text(
                "Each side of a section (Section tab, Land on the right / left) either follows the road or is set to a height.",
            ),
            Block::Bullets(&[
                "Follows the road: the land keeps the height of the road's edge straight out to the Land width (48 m unless typed).",
                "Set to a height: metres over the road (under it when negative; the land follows the road up and down) or a fixed level. It is reached over the Slope width and held from there out to the Land width.",
            ]),
            Block::Text(
                "Either way the land ends at the Land width in an open edge: no slope down to the flat ground and nothing laid past it, so keep it out of the player's sight. Past a road's end it goes on round the end.",
            ),
            Block::Text(
                "Both sides over the road make a cutting, both under it an embankment, one over and one under a road along a hillside.",
            ),
            Block::Text(
                "Where the land of two roads meets, the land is the nearer road's, blended where the two are about as near, so a road high above another does not lay its land over the lower one; along the road the land eases where a section changes it.",
            ),
            Block::Text(
                "A point's Land set here (Point tab) sets the curve of a set side's slope and the land's height at the road's edge.",
            ),
            Block::Heading("Land face size"),
            Block::Text(
                "Land face size (the main road's Line tab) lays the land in faces of 16 m (as before), 8, 4, 2 or 1 m, so the Sculpt tool and its Bumps can shape it finely: the roads' own ground at that size, and the land past it out to the Finer land reach (past it, as before).",
            ),
            Block::Text(
                "The picture repeats as before and the land stays one surface with the roads.",
            ),
            Block::Text(
                "Each halving is about four times the faces. Apply tells three counts and refuses a stage past any of them: choose a larger land face size or a shorter finer land reach.",
            ),
            Block::Bullets(&[
                "The faces, against the game's 524,287.",
                "The course's megabytes, against the 64 MB room for a mod's course.",
                "The most faces one view of the race may hold, against 65,536, and where.",
            ]),
            Block::Heading("Fords"),
            Block::Text(
                "Choose one point and \"Make a ford here\": the road dips under flat water there, as the game's fords do.",
            ),
            Block::Bullets(&[
                "The bed is flat for the bottom's length at the depth, and eases up over a ramp each side.",
                "The water lies at the road's level over the road, the verges and a bank.",
                "The faces under it are wet for the wheels, so the game's splash, sound and slowing happen.",
                "Refused: a depth out of range, a sidewalk beside the ford, water with no picture.",
                "Built with a warning: too steep or uneven, on a junction, too near another ford or the road's end, no bank.",
            ]),
        ],
    },
    Topic {
        name: "Textures",
        blocks: &[
            Block::Bullets(&[
                "The Textures window (K) is a grid of every texture of the game and the enabled mods, docked under the view (closed at first: K or its button opens it); the Item panel's Textures section shows the picked face's pictures.",
                "Filter the grid, size it, hover a texture for where it comes from.",
                "Click a texture to put it on the selected faces; star it as a favourite; right-click it to add it to a collection.",
                "A stage of a mod may add textures of other stages (a click does it) or of your own pictures.",
            ]),
            Block::Heading("How the picture lies on a face"),
            Block::Bullets(&[
                "The Item panel's Picture section works on the selected faces, one undo step each.",
                "Turn left / right turns the picture a quarter, Flip along / across reverses it along or across the face's longest edge, \"Lay along the longest edge\" runs its right along that edge (a road face turned across the road is set right).",
                "\"Lay from above\" lays the picture from the world's x and z (4, 8, 16 or 32 pixels a metre, the nearest to how it is): faces with it join without a seam.",
                "Repeat x2 / Repeat /2 change that scale; so does zooming the picture's window. Shift < > ^ v moves the window.",
                "The Mirror across and Mirror up/down tick boxes, shown once the picture repeats, flip each copy against its neighbour so that the edges meet.",
                "Lay from above, Repeat and Shift give the faces a texture of their own (the same picture laid another way): it is kept in the stage of a mod, or in the edit list of a stage of the game.",
            ]),
            Block::Heading("The picture over a face's own"),
            Block::Bullets(&[
                "\"A texture of the list is put on\" chooses which picture a click sets: \"Face's picture\" (the face's own) or \"Picture over it\" (the second picture, laid over the first).",
                "The section shows the face's two pictures in two boxes (crossed when none) and always offers the picture over's opacity at the picked corners (greyed while the picked face has none): a slider with Set (0 clear, 255 full), \"Fade along the picked corners\" (0 at the first corner picked, full at the last) and \"Delete picture over it\".",
                "Tab picks corners; with faces selected, every corner of them is meant.",
            ]),
        ],
    },
    Topic {
        name: "Picture keys",
        blocks: &[Block::Bullets(&[
            "The Item panel's Picture section has these as buttons; the keys work with faces selected.",
            "Lay the picture from above (L): lays the picture from the world's x and z, so neighbouring faces join without a seam.",
            "Lay the picture along the longest edge (Shift+L): the picture's right runs along the face's longest edge.",
            "Turn the picture left (,) and Turn the picture right (.): a quarter turn each.",
            "Flip the picture along the face and Flip the picture across the face (palette): reverse it along or across the face.",
            "Repeat the picture twice as often (Ctrl+.) and Repeat the picture half as often (Ctrl+,): more or fewer copies of the picture on the face.",
            "Mirror the picture across when it repeats and Mirror the picture up and down when it repeats (palette, switches): each repeated copy is flipped against its neighbour so that the edges meet.",
            "Shift the picture's window left (Ctrl+Left), Shift the picture's window right (Ctrl+Right), Shift the picture's window up (Ctrl+Up) and Shift the picture's window down (Ctrl+Down): move the part of the picture that shows.",
            "Copy picture (Ctrl+T): the face clicked last gives its picture to the other selected faces. Light - ([) and Light + (]) darken or lighten the picked corners by the step.",
        ])],
    },
    Topic {
        name: "Save",
        blocks: &[Block::Bullets(&[
            "Name the mod (the tool shelf) and press Save (Ctrl+S).",
            "The edits go into the mod as an edit list, or, for a stage of the mod's own, as the whole course.",
            "The game sees it when the editor is closed.",
            "A new stage not made yet is made first (New stage, below).",
            "A mod the editor did not make (a folder that is not from its own saves) is asked about first: save into it anyway, choose another name, or cancel.",
            "The line after a save names the mod's folder and name, and says when the mod is off (a mod the editor makes is switched on when the editor is closed; one you switched off stays off).",
        ])],
    },
    Topic {
        name: "New stage",
        blocks: &[Block::Bullets(&[
            "On the advanced page open the list of stages and choose \"new stage\".",
            "The editor opens on blank flat ground, in the look (textures, sky, light, weather) of a game stage; the New stage window has \"Look from\" to choose that stage (the scene is the preview).",
            "Name it in the window, and create it: flat ground with a straight road, or a copy of the blank stage as it is now. The Lines tool is then up, ready for the road.",
            "It is saved in the mod at once. The Tools window's \"Stage details\" shows what its page shows (description, length, road surfaces, temperature) and the time of day it starts at, from the stage itself or its base stage, and the figures that differ from the base's are set.",
            "Its Make the map button draws the stage from above and keeps it as the race's minimap and as the stage page's picture: the whole route fitted to the page, a short road drawn as large as a road of 400 m (so it fills much of the page and is not a speck).",
        ])],
    },
    Topic {
        name: "Race it",
        blocks: &[Block::Bullets(&[
            "Test drive (F9) saves and races the stage as a time trial; Escape comes back to the editor as you left it, its undo history too.",
            "Or close the editor (Esc): a mod the editor made is switched on already (one switched off is switched on in the options menu's mods page).",
            "A stage of a mod is raced through a rally of the mod: make one in the Rallies window (Make and save the rally), then choose it in the game's rally menu.",
        ])],
    },
    Topic {
        name: "Keys",
        blocks: &[
            Block::Heading("Fly and look"),
            Block::Keys(&[
                ("W A S D", "fly; Shift four times faster"),
                ("E / Q", "up / down"),
                ("Mouse wheel", "the camera forward and back"),
                (
                    "Right button",
                    "turn (a click without moving opens the menu of the selection)",
                ),
                ("Ctrl+Space", "the command palette"),
            ]),
            Block::Heading("Views along an axis"),
            Block::Keys(&[
                ("Keypad 1 / 3 / 7", "front / right / top, orthographic"),
                ("Ctrl + keypad 1 / 3 / 7", "back / left / bottom"),
                (
                    "Keypad 5",
                    "perspective or orthographic (the shelf's Orthographic button)",
                ),
                ("Keypad 9", "the opposite side of the view"),
                (
                    "F3",
                    "the second view: a small picture in a corner, perspective while the main view is orthographic and the other way round, looking at the chosen road point or the selection; drag it to turn it, the wheel moves it nearer, its header moves it to a corner, its free corner resizes it",
                ),
                ("Shift+F3", "swaps the second view with the main one"),
                ("Wheel", "zooms about the cursor (orthographic)"),
                ("Middle button", "drags the picture (orthographic)"),
                (
                    "W A S D / Q E",
                    "pan / slide the drawn slice (orthographic)",
                ),
            ]),
            Block::Heading("The whole stage (M)"),
            Block::Keys(&[
                ("Left button", "pans"),
                ("Wheel", "zooms"),
                ("Right button", "turns and tilts"),
                ("W A S D", "pan"),
                ("Q E", "zoom"),
                ("Arrows", "turn and tilt"),
                ("R", "fits the stage again"),
            ]),
            Block::Heading("Windows and tools"),
            Block::Keys(&[
                (
                    "F2",
                    "the cursor in the first field of the box beside the chosen road point (Lines tool)",
                ),
                (
                    "F4",
                    "the outliner: everything you made, grouped; click selects and goes to it, the eye hides it",
                ),
                (
                    "Enter",
                    "makes the new face (applies the line in the Lines tool)",
                ),
                (
                    "Esc",
                    "lets go (a drag, a grab, the selection, the tool); with nothing selected, closes the editor",
                ),
            ]),
            Block::Heading("Pick (Blender keys)"),
            Block::Keys(&[
                ("Click", "picks that item alone"),
                ("Shift+click", "adds to the selection"),
                (
                    "Ctrl+click",
                    "picks the row of faces (corners) from the one picked to the one clicked (Shift+Ctrl adds it)",
                ),
                (
                    "Drag a box",
                    "chooses what is inside (Shift adds, Ctrl lets go)",
                ),
                (
                    "Alt+click",
                    "again at the same place picks the next face under the cursor (Shift: swaps only the face it leaves)",
                ),
                (
                    "Tab",
                    "switches picking faces and corners (shown at the top right)",
                ),
            ]),
            Block::Heading("Move"),
            Block::Keys(&[
                (
                    "X, Y, Z (while grabbing)",
                    "lock an axis; the same key lets it go",
                ),
                (
                    "Digits, minus, point (grabbing along an axis)",
                    "the distance in metres; Backspace edits",
                ),
                (
                    "Click or Enter (while grabbing)",
                    "keeps the move (one undo step)",
                ),
                ("Escape or right click (while grabbing)", "cancels it"),
                ("Drag a handle axis", "moves along it"),
                (
                    "R, then the mouse",
                    "turns the picked faces or corners about their middle (half a degree a pixel)",
                ),
                ("X, Y, Z (while turning)", "turn about that axis instead"),
                (
                    "S (while turning)",
                    "scales instead: along every axis, then X, Y, Z along one (the same key again: all); R turns again",
                ),
                (
                    "Digits, minus, point (turning or scaling)",
                    "the degrees more than they have, or the factor (faces and corners have no angle of their own to set); Backspace edits",
                ),
                (
                    "Click or Enter (turning or scaling)",
                    "keeps it (one undo step); Escape or a right click gives it back",
                ),
            ]),
            Block::Heading("The rest of the keys"),
            Block::Text(
                "The keys of the commands (tools, save and undo, hide, merge, the picture and light keys, the views and windows) are in the Commands topic, made from the one table the shelf, the palette and the right-click menu use too.",
            ),
            Block::Heading("Merge corners"),
            Block::Text(
                "Picking corners: click the first corner and Shift+click the second (Shift+click adds more), press Ctrl+J and choose At first, At last or At middle (the end edges of two walls merge top with top, foot with foot).",
            ),
            Block::Heading("Merge in pairs, collapse a strip"),
            Block::Text(
                "Ctrl+Shift+J merges two rows of picked corners in pairs: each corner of the row picked first meets the nearest of the other row. It needs at least four corners, an even number.",
            ),
            Block::Text(
                "Collapse the faces (Edit section) collapses the shorter edges of a strip of picked faces.",
            ),
            Block::Text(
                "Both ask where the corners meet (onto one row, the top or bottom, or the middle), delete the faces left with no area and are one undo step. Hover the button or an entry to see the pairs as lines.",
            ),
            Block::Heading("New faces"),
            Block::Text(
                "Pick the tool, click the ground for each corner, then make it (Enter); undo deletes it again. Deleting an object shows after the stage is loaded again.",
            ),
            Block::Heading("New objects (key 3), Lines (key 4)"),
            Block::Text(
                "The New object tool and the Lines tool have topics of their own: New objects, Lines, Lines: walls and presets, Lines: roads and junctions.",
            ),
        ],
    },
    Topic {
        name: COMMANDS_TOPIC_NAME,
        blocks: &[
            Block::Heading("The command palette (Ctrl+Space)"),
            Block::Bullets(&[
                "Ctrl+Space opens a box to type in: type a few letters of what you want (\"mirr\", \"wall\", \"light\") and the commands that match are listed, best first, with their key and group at the right.",
                "Up and Down choose, Enter does the chosen one, Escape closes. A command that cannot be done now is greyed and says why in red; Enter on it says the same in the status line.",
                "The commands of the open mod mode (its tools and commands) are in the list too.",
                "The star at the right of a line (or Ctrl+F on the chosen line) makes the command a favourite: it is listed first in the right-click menu wherever it is about what was clicked. Click the star again to take it off. The favourites are kept with the interface settings; a mode's commands can be favourites too.",
            ]),
            Block::Heading("The right-click menu"),
            Block::Bullets(&[
                "A right click in the view that does not move the mouse opens a menu at the cursor. Greyed lines say why.",
                "First come your favourites (starred in the palette) that are about what was clicked: a face, an object, a corner, a line's point or nothing.",
                "Then, outside the Lines tool: Delete, Hide, Copy picture, Collapse the faces, Lay from above, Light - and +, Wall line from these faces, Frame the picked face, Select nothing, and the open mod mode's commands.",
                "Collapse the faces opens the same choice as the Edit section's button: onto the top, onto the bottom or to the middle.",
                "The keyboard works the menu: Up and Down move the highlight, Right or Enter does the highlighted line (or opens its choices), Left goes back (from Collapse's choices to the menu) and Escape closes. While a menu is open the editor's other keys wait.",
                "A right click on a face that is not selected picks it first (the Move tool); on a selected face the selection stays.",
                "In the Lines tool the menu is about the line.",
                "On a point (it is chosen; the chosen points stay when it is among them): Split here, Start line here, Finish line here; T junction, left, T junction, right, Fork, left, Fork, right, Crossroads, Square corner, left, Square corner, right; Start a side road here; Start a section here; Bend radius of the point; Delete the point; the point's box (F2).",
                "On a line's curve (that line is chosen): Join these lines, Reverse the race direction, Apply the line, Delete the line, Select the whole line.",
                "On the ground: a new road, wall, pole or stream line started there.",
                "A line that cannot be done is greyed, with the reason in its hover. Favourites about a line's point come first.",
                "Holding the right button and moving the mouse more than 4 pixels (at the usual text size; it grows with the text) turns the camera as before; the menu does not open then.",
            ]),
            Block::Heading("Every command and its key"),
        ],
    },
    Topic {
        name: "Windows and the interface",
        blocks: &[Block::Bullets(&[
            "The tools: Move tool (1), New face tool (2), New object tool (3), Lines tool (4) and Sculpt tool (5).",
            "Item panel (N), Tool shelf (T) and Textures window (K) show or hide those windows. Stage details window, Sections window, Rallies window, Objects window, Pace notes window, Messages window and New stage window open the others; Outliner (F4) lists everything made, by group.",
            "Junctions row opens or folds the row of the Item panel's Point tab that places a T, a fork, a crossroads or a square corner on the chosen road point.",
            "Next-step strip shows or hides the strip along the top of the view: road, details, map, rally, mod on, test drive.",
            "Bigger interface (Ctrl+=) and Smaller interface (Ctrl+-) make the text and windows a step bigger or smaller; Interface at its usual size (Ctrl+0) puts them back.",
            "Reset the windows puts every window back at its first place and size, none covering another, as on a first run.",
            "Play the pace note says the selected pace note's call with the co-driver's recordings; Add a pace note here adds an auto corner at the camera (both in the palette; see Pace notes).",
        ])],
    },
    Topic {
        name: "Checking the stage",
        blocks: &[Block::Bullets(&[
            "Wireframe (Z) draws the faces round the camera as lines. Gaps in red (V) shows edges no other face covers; Overlaps in magenta (B) shows faces lying on each other (, and . then jump between the overlaps).",
            "Work light (Alt+L, in the Tools window's View group) lights the editor's picture and thins its fog, to see the work on a dark stage, a night look or a join; its slider sets how bright (at the most: the plain light, no fog). Faces dark by their own corner light come up too.",
            "It is only the view: nothing is saved with it or marked unsaved, and a test drive and the race keep the stage's own light. It starts off each time the editor opens and comes back after a test drive.",
            "The whole stage (M) shows every face from above; Map window (Shift+M) opens a small map of the stage beside the 3D view: click it to move the camera there, double click to look at the place.",
            "Make the stage's map (palette) draws the stage from above as the game's route maps are drawn and shows it; the stage must be saved for it to be written.",
            "Show the problem (Shift+P) puts the camera where a road line that was refused is at fault.",
            "A mod mode may list places (the join editor lists the course's joins, in driving order, each with its count of hand-made entries): they are in a list, the first of the Item panel's sections, and marked with their names on the map window. Go (or a click on the name, or on a mark of the map) puts the camera behind the place and above it, looking along the road; Next place (PageDown) and Previous place (PageUp) go through the list. The place gone to last on each course is kept, and the editor goes back to it when the mode opens on that course again.",
            "Test drive (F9) saves and races the stage as a time trial from the checkpoint nearest the camera; Esc comes back to the editor as you left it: the undo and redo steps, the road lines' Apply history, the picks, the tool and the view.",
            "Place the car (P) and Camera behind the car (C) put the car on the ground and the camera behind it; Fly faster (Keypad +) and Fly slower (Keypad -) change the flying speed.",
        ])],
    },
    Topic {
        name: "Roads: ends, looks, timing",
        blocks: &[
            Block::Heading("Lines"),
            Block::Bullets(&[
                "Apply the line (Enter) builds the line being edited. Next line is the road, Next line is a wall, Next line is poles and Next line is a stream (palette) press the Lines tool's New line buttons: the next click starts that line.",
                "Join these lines joins the line being edited with the line of its kind whose end is within 1 m of one of its ends. Reverse the race direction turns the main road round: its last point becomes the first, so the start and the finish swap.",
                "Numbers of the chosen road point (F2) puts the cursor in the box of the chosen road point: height, bend radius or kerb radius, and road width.",
            ]),
            Block::Heading("Start and finish"),
            Block::Bullets(&[
                "Road ends at its points (the main road's settings, on for new road lines): the road you draw is the whole road, and its run-up and run-out lie inside it, with the start line a run-up's length after the first point and the finish line a run-out's length before the last.",
                "Start line here and Finish line here (the Point tab, on one chosen point of the main road) put the start or the finish line there instead; the view draws the start line in green and the finish line in red before Apply. A line too short for its run-up is refused, with the reason.",
                "Reverse the race direction swaps them: the route, splits, checkpoints and cameras follow on the next Apply.",
            ]),
            Block::Heading("The main road's Line tab"),
            Block::Bullets(&[
                "Splits every (at least 100 m) spaces the timed splits along the main road from the start.",
                "A split placed on a point (Point tab, Split here) is kept besides them. A spaced split nearer than 100 m to a placed one is left out.",
                "A placed split nearer than 100 m to the start, the finish or another placed split is refused, with the metres to move it.",
                "A stage has at most 16 timed places: the start, the splits and the finish.",
                "Preview before Apply draws a see-through picture of the road, its kerbs and sidewalks, the verges and the ground beside them as Apply would make them. It follows the line when a point is let go.",
                "The status line at the top of the Item panel says how far the preview's build is and why it cannot be made, with a Show the problem button when the refusal has a place.",
                "Gates stands the game's own posts each side of the road at the start line, at every split and at the finish line, as its stages have them. Apply puts them again where the timed places are; one you move or delete stays as you left it.",
                "The Point tab of the line's first and last points has the end's own Kerb radius and Junction blend.",
                "Kerb radius (a secondary road's ends) rounds the corners where that end meets another road: 0 is sharp, 60 m the most, 3 m unless set. A radius the roads' edges have no room for is made smaller.",
                "Junction blend is the metres over which the road eases into a junction at that end (8 m unless set). The longer of a road's two is also the room kept between two near junctions on a bent road.",
                "Grass or a line drawn along a road picture's sides goes round a junction's corners. The Road band's \"Edges drawn in the picture\" says how wide it is: measured from the picture, 0 for none.",
                "A secondary road ends on another by having its last point on that road. Where it meets or crosses a road a junction is made: the faces join with no step or seam.",
                "A side road may leave at a shallow angle, from 5 degrees up (a fork), and a junction may stand at any height and grade.",
                "Closed to cars (the Point tab of a secondary road's end that meets another road) stands the game's Road Closed barrier across the road: one straight concrete bar sunk into the ground, each end going on to the wall beside the road (or just past the edge where there is none), one Road Closed board over the road facing the junction, and cones in front if asked. It stands about 9 m beyond the edge of the road it meets unless set, on the nearest place the road is already cut across, never in the junction, and is made again from the road at every Apply. A car meets it there, with no face cut. The main road cannot be closed.",
            ]),
            Block::Heading("Streams"),
            Block::Bullets(&[
                "A stream is cut into the ground along its line and laid as the game's streams are: flat water at its level with a water picture over it, a bed below that is wet for the wheels (splash, sound, slowing), and banks that rise from the water's edge to the ground.",
                "The water lies under the lowest ground beside it by Water below the ground, and follows the ground along the line. The channel closes to the ground at both ends.",
                "Where the line comes near a road, the road needs a ford there (the stream stops short of the ford's banks) or the stream must be set to pass under the road as a small bridge; a road with neither refuses the stream, naming the place.",
                "Pass under roads as a small bridge: where the line crosses a road (square to it, on a straight, away from junctions and fords) the road keeps its height and faces as the deck.",
                "The water dips under the road, stone walls with an arch picture close the channel's two mouths at the road's edges, and nothing under or beside the deck is driven on.",
                "The pictures are those of the game's own culvert, brought into the stage when it has none.",
            ]),
            Block::Heading("Junctions, looks, laying again and timing"),
            Block::Bullets(&[
                "Where roads meet, each road ends at a line across it a little before the junction, and one middle piece fills the space between.",
                "The middle is of the surface most of the roads have there (tarmac, gravel, mud, snow) and shows the picture most of those roads have. On a tie it is the road told to run through the place, then the main road, then the wider road.",
                "The roads of another picture fade into it along their arms, as kerbs, sidewalks and verges of two pictures do round a corner.",
                "Kerbs and sidewalks go round the corners by the kerb radius, and the heights are one surface.",
                "Each arm follows its road as it bends, so forks of a few degrees and junctions on bends have their middle too; a junction whose middle cannot be laid is laid without one (sharp corners) and told by a warning with the reason.",
                "On a road that turns, Left and Right of the Junctions row still mean the sides as you drive from point 1 to the last point (the arrows on the road show them).",
                "A road's looks come from its sections: the Section tab's Road looks lists ready-made runs of the game's own roads (dirt road, dashed tarmac, snow tracks, painted lettering) and your own; click one to lay it on the section.",
                "Lay the stage again from the lines (the main road's panel) lays the whole stage from its road lines alone, as a first Apply does, and builds the other lines on it again. Hand work since (sculpted ground, faces, objects, looks) is not kept; it asks first and lists what it would leave out. Ctrl+Z takes it back.",
                "Time the stage (Stage details window, Computer drivers' times) has the game's own computer driver drive the stage (save it first) and fills the class times, the fastest rivals' times and the arcade's clock from what it took; Time the stage again makes them anew.",
            ]),
        ],
    },
    Topic {
        name: "Gamepad",
        blocks: &[Block::Keys(&[
            ("Left stick", "flies"),
            ("Right stick", "turns"),
            ("Triggers", "go down / up"),
            ("A", "picks at the cross"),
            ("B", "deletes"),
            ("X", "next face"),
            ("Y", "faces / corner (or makes the new face)"),
            ("Shoulders", "undo / redo"),
            ("D-pad", "nudges x / z"),
            ("Stick presses", "nudge y"),
            ("Back", "the speed"),
            ("Start", "saves"),
            ("Back and Start together", "close"),
        ])],
    },
    Topic {
        name: "Sections",
        blocks: &[
            Block::Text(
                "A stage can be cut into sections at checkpoints, each with its own look: light, fog colour, sun, the cars' lights, rain or snow and the sky. The look changes gradually between two checkpoints, or all at once where the section starts. The Sections button of the Tools window opens the window.",
            ),
            Block::Heading("Add a section"),
            Block::Bullets(&[
                "Choose the checkpoint it starts at: type it, press Here (the checkpoint nearest the camera) or Pick on the route and click a dot of the route.",
                "Choose whose look it takes (the stage's own, a stage of the game or of a mod) and press Add the section. The look comes in over the 20 checkpoints before it where there is room.",
                "Then choose the section in the list and change its name, its start, how many checkpoints the look takes to come in, its sky slot and the look's colours, light, sun, weather and the cars' lights.",
            ]),
            Block::Heading("On the route"),
            Block::Text(
                "While the window is open the route is drawn in the scene: each section in a colour, a blend drawn thick and passing from the colour before to its own.",
            ),
            Block::Text(
                "Show the look at the camera makes the scene wear the look in force where the camera is, the same the race uses. Switch it off to see the stage's own.",
            ),
            Block::Heading("Several mods"),
            Block::Text(
                "When more than one mod, in force or only installed, keeps sections for a stage of the game, the window lists them with their number of sections and the one the race uses (the first in force; a later one is left out, as the mods page says).",
            ),
            Block::Text("Click one to load its sections for editing; Ctrl+S saves into that mod."),
            Block::Text(
                "On a stage of the game the window always shows the list, with a name field and two buttons:",
            ),
            Block::Bullets(&[
                "\"Start from the stage's own (a new mod)\" drops the sections shown and opens one plain section in the stage's own look.",
                "\"Copy into a new mod\" puts the sections being edited into the new mod.",
            ]),
            Block::Text(
                "Ctrl+S then makes the mod and saves into it. A name that is not a mod's, or is taken by an installed mod, is refused with the reason.",
            ),
            Block::Text(
                "Switch the new mod on in the options menu's mods page to race it; while another mod in force has sections for the stage, that one is read first.",
            ),
            Block::Heading("Saving"),
            Block::Text(
                "The sections are saved with the stage of the mod (Ctrl+S): sections.toml and the .look files in the stage's folder.",
            ),
            Block::Text(
                "A stage of the game keeps none: make a stage of the mod from it (the Item panel's New stage of a mod from this one) and the sections go into it.",
            ),
            Block::Text(
                "Undo and Redo of the window (or Ctrl+Z / Ctrl+Y while it is the window in use) take its steps back.",
            ),
        ],
    },
    Topic {
        name: "Pace notes",
        blocks: &[
            Block::Text(
                "A stage of a mod has the co-driver's calls in its pacenotes.toml, saved with the stage (Ctrl+S). The Pace notes button of the shelf's Stage and mod group (or Ctrl+Space, \"Pace notes window\") opens the window; each change is a step of undo.",
            ),
            Block::Heading("The list"),
            Block::Bullets(&[
                "A tab for each direction of the route. A direction the file does not list keeps the course's own calls; \"Give it calls of its own\" lists it (empty: the co-driver is silent).",
                "Each row: the note's place in metres from the start line (and its end), what the co-driver says (the distance word, or \"into\" when it is joined to the note before), the HUD sign, the grade the game gives an auto corner (the turn and the length it is measured over) and where the call is heard.",
                "Grades are the game's: 1 is the gentlest, 5 the sharpest.",
                "A red row is a note the game would refuse (the reason on hover; saving waits) or one whose road point was deleted (it stays at its metres until moved).",
            ]),
            Block::Heading("A note"),
            Block::Bullets(&[
                "Click a row (or its mark in the view) to select it. Its start and end are typed, or picked on the route; moving the start moves the end with it.",
                "Call and the words after it are chosen from the game's recordings only; Long is for a graded corner; Said apart keeps the next note from being joined with \"into\".",
                "Play says the call as the race does; Show puts the camera behind the note; Delete deletes it.",
                "Add a note: type its place, press Here (the checkpoint nearest the camera) or Pick on the route, choose the call and press Add the note. Ctrl+Space \"Add a pace note here\" adds an auto corner at the camera.",
            ]),
            Block::Heading("In the view"),
            Block::Text(
                "Each note of the window's direction has a pole at its start, with its number (and its words when near), and a ring at its end. The selected note's stretch is drawn along the route, with the place its call is heard.",
            ),
            Block::Text(
                "Drag a pole to move the note along the route, a ring to move its end. The right button gives the move back.",
            ),
            Block::Heading("Import"),
            Block::Text(
                "A copy of one of the game's stages keeps the game's calls in its course: Import the course's calls turns them into notes, as a start. A stage built from a road line has none.",
            ),
        ],
    },
];

/// The topic of the keys (its text also tells the flying speed now).
const KEYS_TOPIC_NAME: &str = "Keys";
const COMMANDS_TOPIC_NAME: &str = "Commands";

/// How wide the list of topics is, in font heights.
const LIST_EMS: f32 = 17.0;

/// Where a result of the search takes the reader in its topic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HelpTarget {
    /// The paragraph with this number (see `paragraph_texts`).
    Paragraph(usize),
    /// The row of this command in the Commands topic.
    Command(Cmd),
}

/// The help's search: what is typed, and what the topic opened from a result shows marked.
#[derive(Default)]
pub struct Search {
    query: String,
    /// The field takes the keyboard in the next frame (Ctrl+F).
    focus: bool,
    /// The result the arrow keys stand on (among the ones that can be opened).
    chosen: usize,
    /// The words of the search whose result was opened, marked in the topic they opened.
    marks: Vec<String>,
    /// The topic the marks are for.
    marked_topic: usize,
    /// Where the topic scrolls to, until it has.
    target: Option<HelpTarget>,
}

impl Search {
    /// Puts the search away: the field, the marks and the place to scroll to.
    fn clear(&mut self) {
        self.query.clear();
        self.marks.clear();
        self.target = None;
        self.chosen = 0;
    }
}

/// The colour of the words found.
const FOUND: [f32; 4] = [1.0, 0.82, 0.25, 1.0];
/// The colour of a topic's name among the results.
const RESULT_TITLE: [f32; 4] = [0.55, 0.8, 1.0, 1.0];
/// The colour of the outline round the result under the arrow keys or the mouse.
const RESULT_OUTLINE: [f32; 4] = [0.55, 0.8, 1.0, 0.8];
/// The most of one paragraph a result shows, in bytes.
const SNIPPET: usize = 240;
/// The most paragraphs a result shows for one topic, and the most commands.
const PARAGRAPHS_SHOWN: usize = 5;
const COMMANDS_SHOWN: usize = 12;

/// What a topic's text shows marked: the words, and the paragraph to scroll to.
struct Marked<'a> {
    words: &'a [String],
    target: Option<HelpTarget>,
}

impl Marked<'_> {
    /// The paragraph `n` is drawn: scrolls to it when it is the one asked for.
    fn reach(&self, ui: &Ui, n: usize) {
        if self.target == Some(HelpTarget::Paragraph(n)) {
            ui.set_scroll_here_y(0.1);
        }
    }
}

/// The paragraphs of a topic's blocks, one each: a heading, a text, a bullet, a row of keys, in the
/// order they are drawn (`blocks_ui` counts the same way).
fn paragraph_texts(blocks: &[Block]) -> Vec<String> {
    let mut out = Vec::new();
    for block in blocks {
        match block {
            Block::Heading(text) | Block::Text(text) => out.push((*text).to_owned()),
            Block::Bullets(lines) => out.extend(lines.iter().map(|l| (*l).to_owned())),
            Block::Keys(rows) => out.extend(rows.iter().map(|(k, what)| format!("{k}: {what}"))),
        }
    }
    out
}

/// A text wrapped like `text_wrapped`, with the words found in colour.
fn marked_wrapped(ui: &Ui, text: &str, words: &[String]) {
    let found = help_search::spans(text, words);
    if found.is_empty() {
        ui.text_wrapped(text);
        return;
    }
    let space = ui.calc_text_size(" ")[0];
    let mut limit = ui.content_region_avail()[0];
    let mut used = 0.0;
    let mut line_start = true;
    let mut at = 0;
    while at < text.len() {
        // The next word: up to the next blank.
        let rest = &text[at..];
        let skipped = rest.len() - rest.trim_start().len();
        at += skipped;
        let rest = &text[at..];
        if rest.is_empty() {
            break;
        }
        let end = at + rest.find(char::is_whitespace).unwrap_or(rest.len());
        // The word cut where the found parts begin and end.
        let mut pieces: Vec<(&str, bool)> = Vec::new();
        let mut from = at;
        for r in &found {
            if r.end <= from || r.start >= end {
                continue;
            }
            if r.start > from {
                pieces.push((&text[from..r.start], false));
            }
            let (lo, hi) = (r.start.max(from), r.end.min(end));
            pieces.push((&text[lo..hi], true));
            from = hi;
        }
        if from < end {
            pieces.push((&text[from..end], false));
        }
        let width: f32 = pieces.iter().map(|(t, _)| ui.calc_text_size(t)[0]).sum();
        if !line_start && used + space + width > limit {
            // A new line: the room is the whole width.
            limit = ui.content_region_avail()[0];
            used = 0.0;
            line_start = true;
        }
        for (n, (piece, marked)) in pieces.iter().enumerate() {
            if !line_start {
                ui.same_line_with_spacing(0.0, if n == 0 { space } else { 0.0 });
            }
            if *marked {
                ui.text_colored(FOUND, piece);
            } else {
                ui.text(piece);
            }
            line_start = false;
        }
        used += if used > 0.0 { space } else { 0.0 } + width;
        at = end;
    }
}

/// The text of a topic: its blocks.
fn blocks_ui(ui: &Ui, blocks: &[Block], marked: &Marked) {
    let _wrap = ui.push_text_wrap_pos(0.0);
    let mut n = 0;
    for block in blocks {
        match block {
            Block::Heading(text) => {
                marked.reach(ui, n);
                n += 1;
                ui.spacing();
                ui.separator_with_text(text);
            }
            Block::Text(text) => {
                marked.reach(ui, n);
                n += 1;
                marked_wrapped(ui, text, marked.words);
                ui.spacing();
            }
            Block::Bullets(lines) => {
                for line in *lines {
                    marked.reach(ui, n);
                    n += 1;
                    ui.bullet();
                    ui.same_line();
                    marked_wrapped(ui, line, marked.words);
                }
                ui.spacing();
            }
            Block::Keys(rows) => keys_table(ui, rows, marked, &mut n),
        }
    }
}

/// Keys and what they do, as a table of two columns; `n` counts the paragraphs.
fn keys_table(ui: &Ui, rows: &[(&str, &str)], marked: &Marked, n: &mut usize) {
    let flags = TableFlags::BORDERS | TableFlags::ROW_BG;
    let Some(_table) = ui.begin_table_with_flags("keys", 2, flags) else {
        *n += rows.len();
        return;
    };
    ui.table_setup_column_stretch_weight("Key", TableColumnFlags::NONE, 1.0);
    ui.table_setup_column_stretch_weight("What it does", TableColumnFlags::NONE, 2.0);
    ui.table_headers_row();
    for (key, what) in rows {
        ui.table_next_row();
        ui.table_next_column();
        marked.reach(ui, *n);
        *n += 1;
        marked_wrapped(ui, key, marked.words);
        ui.table_next_column();
        marked_wrapped(ui, what, marked.words);
    }
}

/// The table of every command with its key, from the one table of commands, a group at a time.
fn commands_table(ui: &Ui, marked: &Marked) {
    use rc2k_core::stage_edit::commands::Group;
    for group in Group::ALL {
        ui.separator_with_text(group.name());
        let flags = TableFlags::BORDERS | TableFlags::ROW_BG;
        let Some(_table) =
            ui.begin_table_with_flags(format!("commands {}", group.name()), 2, flags)
        else {
            continue;
        };
        ui.table_setup_column_stretch_weight("Command (key)", TableColumnFlags::NONE, 1.0);
        ui.table_setup_column_stretch_weight("What it does", TableColumnFlags::NONE, 2.0);
        ui.table_headers_row();
        for cmd in Cmd::all().filter(|c| c.info().group == group) {
            ui.table_next_row();
            ui.table_next_column();
            if marked.target == Some(HelpTarget::Command(cmd)) {
                ui.set_scroll_here_y(0.3);
            }
            marked_wrapped(ui, &cmd.label_with_key(), marked.words);
            ui.table_next_column();
            marked_wrapped(ui, cmd.info().help, marked.words);
        }
    }
}

/// What the help says of a mode with entries its course is built from.
const BUILT_AGAIN: &str = "Some of this mode's entries are what its course is built from: a change of one shows only once the course is built again. \"Build the course again\" is in the Entries section of the Item panel and in the banner over the view; it can take a while, and what is picked is kept. Until then the banner and the status line count the changes not built yet, and the view may be out of date. A mode may draw what they will do over the view meanwhile (the join editor's overlay \"Changes not built yet\", in the shelf's Mod overlays).";

/// `BUILT_AGAIN`, for a mode that has such entries.
fn built_again_note(a: &super::mode::Available) -> Option<&'static str> {
    a.spec
        .kinds
        .iter()
        .any(|kind| kind.phase == rc2k_program::editor::entry::Phase::BeforeBuild)
        .then_some(BUILT_AGAIN)
}

/// The topic of one mod mode: what it says about itself, its tools and its commands.
fn mode_ui(ui: &Ui, a: &super::mode::Available) {
    let _wrap = ui.push_text_wrap_pos(0.0);
    // A help of several lines: the first says what it is about, the others are the points.
    let mut lines = a.spec.help.lines();
    if let Some(first) = lines.next() {
        ui.text_wrapped(first);
        for line in lines {
            ui.bullet();
            ui.same_line();
            ui.text_wrapped(line);
        }
        ui.spacing();
    }
    if let Some(note) = built_again_note(a) {
        ui.text_wrapped(note);
        ui.spacing();
    }
    if !a.spec.tools.is_empty() {
        ui.separator_with_text("Tools");
        let flags = TableFlags::BORDERS | TableFlags::ROW_BG;
        if let Some(_table) = ui.begin_table_with_flags("mode tools", 2, flags) {
            ui.table_setup_column_stretch_weight("Tool (key)", TableColumnFlags::NONE, 1.0);
            ui.table_setup_column_stretch_weight("What it does", TableColumnFlags::NONE, 2.0);
            ui.table_headers_row();
            for tool in &a.spec.tools {
                let key = tool.key.map_or_else(|| "no key".to_owned(), |k| k.name());
                ui.table_next_row();
                ui.table_next_column();
                ui.text_wrapped(format!("{} ({key})", tool.label));
                ui.table_next_column();
                ui.text_wrapped(&tool.hint);
            }
        }
    }
    if !a.spec.commands.is_empty() {
        ui.separator_with_text("Commands");
        let flags = TableFlags::BORDERS | TableFlags::ROW_BG;
        if let Some(_table) = ui.begin_table_with_flags("mode commands", 2, flags) {
            ui.table_setup_column_stretch_weight("Command", TableColumnFlags::NONE, 2.0);
            ui.table_setup_column_stretch_weight("Key", TableColumnFlags::NONE, 1.0);
            ui.table_headers_row();
            for command in &a.spec.commands {
                let key = command
                    .key
                    .map_or_else(|| "no key".to_owned(), |k| k.name());
                ui.table_next_row();
                ui.table_next_column();
                ui.text_wrapped(&command.label);
                ui.table_next_column();
                ui.text_wrapped(key);
            }
        }
    }
}

/// The paragraphs of a mod mode's topic: its help's lines, its tools and its commands.
fn mode_paragraphs(a: &super::mode::Available) -> Vec<String> {
    let mut out: Vec<String> = a.spec.help.lines().map(str::to_owned).collect();
    out.extend(built_again_note(a).map(str::to_owned));
    out.extend(
        a.spec
            .tools
            .iter()
            .map(|t| format!("{}: {}", t.label, t.hint)),
    );
    out.extend(a.spec.commands.iter().map(|c| c.label.clone()));
    out
}

/// What the search found in one topic: its place in the list and its paragraphs, best first.
struct Found {
    topic: usize,
    name: String,
    texts: Vec<String>,
    hits: Vec<usize>,
}

/// The topics the words are in (the editor's, then the modes') and the commands.
fn search(editor: &Editor, offered: &[usize], words: &[String]) -> (Vec<Found>, Vec<Cmd>) {
    let mut found = Vec::new();
    let mut consider = |topic: usize, name: String, texts: Vec<String>| {
        let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
        if help_search::topic_matches(&name, &refs, words) {
            let hits = help_search::paragraph_hits(&refs, words);
            found.push(Found {
                topic,
                name,
                texts,
                hits,
            });
        }
    };
    for (n, topic) in TOPICS.iter().enumerate() {
        consider(n, topic.name.to_owned(), paragraph_texts(topic.blocks));
    }
    for (n, &at) in offered.iter().enumerate() {
        let a = &editor.modes.available[at];
        consider(
            TOPICS.len() + n,
            format!("Mod: {}", a.spec.label),
            mode_paragraphs(a),
        );
    }
    let all: Vec<Cmd> = Cmd::all().collect();
    let items: Vec<(String, String)> = all
        .iter()
        .map(|c| (c.label_with_key(), c.info().help.to_owned()))
        .collect();
    let commands = help_search::command_hits(&items, words)
        .into_iter()
        .map(|n| all[n])
        .collect();
    (found, commands)
}

/// A result of the search that can be opened.
#[derive(Clone, Copy)]
enum Open {
    Topic(usize),
    Paragraph(usize, usize),
    Command(Cmd),
}

/// One result: what `draw` puts in it is outlined when it is the chosen one or under the mouse;
/// the click is told. The room is the width left and the height `draw` took.
fn result_row(ui: &Ui, id: &str, chosen: bool, draw: impl FnOnce()) -> bool {
    let start = ui.cursor_screen_pos();
    let width = ui.content_region_avail()[0];
    draw();
    let height = (ui.item_rect_max()[1] - start[1]).max(1.0);
    ui.set_cursor_screen_pos(start);
    let clicked = ui.invisible_button(id, [width, height]);
    if chosen || ui.is_item_hovered() {
        let list = ui.get_window_draw_list();
        list.add_rect(start, [start[0] + width, start[1] + height], RESULT_OUTLINE)
            .build();
    }
    clicked
}

/// The results of a search, as the right half shows them, and the one the reader asked to open (by
/// a click, or Enter on the chosen one).
fn results_ui(
    ui: &Ui,
    search: &mut Search,
    found: &[Found],
    commands: &[Cmd],
    words: &[String],
    steps: i32,
) -> Option<Open> {
    let _wrap = ui.push_text_wrap_pos(0.0);
    // What can be opened, in the order it is drawn.
    let mut openable: Vec<Open> = commands
        .iter()
        .take(COMMANDS_SHOWN)
        .map(|&c| Open::Command(c))
        .collect();
    for f in found {
        openable.push(Open::Topic(f.topic));
        openable.extend(
            f.hits
                .iter()
                .take(PARAGRAPHS_SHOWN)
                .map(|&p| Open::Paragraph(f.topic, p)),
        );
    }
    if openable.is_empty() {
        ui.text_disabled("nothing found");
        return None;
    }
    search.chosen = rc2k_core::stage_edit::commands::step_choice(
        search.chosen.min(openable.len() - 1),
        steps,
        openable.len(),
    );
    let mut next = 0;
    let mut opened = None;
    let mut row = |ui: &Ui, id: String, draw: &dyn Fn()| {
        let here = next == search.chosen;
        if here && steps != 0 {
            ui.set_scroll_here_y(0.5);
        }
        if result_row(ui, &id, here, draw) {
            opened = Some(openable[next]);
        }
        next += 1;
    };
    if !commands.is_empty() {
        ui.separator_with_text("Commands");
        for (n, cmd) in commands.iter().take(COMMANDS_SHOWN).enumerate() {
            row(ui, format!("##command{n}"), &|| {
                marked_wrapped(ui, &cmd.label_with_key(), words);
                ui.indent();
                let _dim = ui.push_style_color(StyleColor::Text, [0.7, 0.7, 0.7, 1.0]);
                marked_wrapped(ui, cmd.info().help, words);
                ui.unindent();
            });
        }
        if commands.len() > COMMANDS_SHOWN {
            ui.text_disabled(format!(
                "... and {} more commands (open the Commands topic)",
                commands.len() - COMMANDS_SHOWN
            ));
        }
    }
    if !found.is_empty() {
        ui.separator_with_text("Topics");
    }
    for f in found {
        row(ui, format!("##topic{}", f.topic), &|| {
            let _title = ui.push_style_color(StyleColor::Text, RESULT_TITLE);
            ui.text(&f.name);
        });
        for &p in f.hits.iter().take(PARAGRAPHS_SHOWN) {
            row(ui, format!("##para{}_{p}", f.topic), &|| {
                let text = &f.texts[p];
                let found_at = help_search::spans(text, words);
                let range = help_search::snippet(text, &found_at, SNIPPET);
                let shown = format!(
                    "{}{}{}",
                    if range.start > 0 { "... " } else { "" },
                    &text[range.clone()],
                    if range.end < text.len() { " ..." } else { "" }
                );
                ui.indent();
                marked_wrapped(ui, &shown, words);
                ui.unindent();
            });
        }
        if f.hits.len() > PARAGRAPHS_SHOWN {
            ui.indent();
            ui.text_disabled(format!(
                "... and {} more paragraphs",
                f.hits.len() - PARAGRAPHS_SHOWN
            ));
            ui.unindent();
        }
    }
    if ui.is_key_pressed(Key::Enter) || ui.is_key_pressed(Key::KeypadEnter) {
        opened = opened.or_else(|| openable.get(search.chosen).copied());
    }
    opened
}

/// The search field at the top of the window (Ctrl+F takes the keyboard to it).
fn search_field(ui: &Ui, search: &mut Search) {
    if ui.is_window_focused() && ui.io().key_ctrl() && ui.is_key_pressed(Key::F) {
        search.focus = true;
    }
    let clear_width = ui.calc_text_size("Clear")[0] + ui.clone_style().frame_padding()[0] * 2.0;
    ui.set_next_item_width(-(clear_width + ui.clone_style().item_spacing()[0]));
    if std::mem::take(&mut search.focus) {
        ui.set_keyboard_focus_here();
    }
    let before = search.query.clone();
    ui.input_text("##help_search", &mut search.query)
        .hint("search the help and the commands (Ctrl+F)")
        .build();
    if search.query != before {
        // A new search: what was marked from the last is let go.
        search.marks.clear();
        search.target = None;
        search.chosen = 0;
    }
    ui.same_line();
    let off = ui.begin_disabled_with_cond(search.query.is_empty() && search.marks.is_empty());
    if ui.button("Clear") {
        search.clear();
    }
    drop(off);
}

/// The list of topics (the editor's, then a mod's mode each) and the text of the one chosen; with a
/// search typed, the topics that have its words and the results.
fn topics_ui(ui: &Ui, editor: &mut Editor) {
    let offered = super::mod_ui::offered(editor);
    let count = TOPICS.len() + offered.len();
    editor.panels.help_topic = editor.panels.help_topic.min(count - 1);
    let chosen = editor.panels.help_topic;
    let width = ui.current_font_size() * LIST_EMS;
    let words = help_search::query_words(&editor.help_search.query);
    let searched = (!words.is_empty()).then(|| search(editor, &offered, &words));
    let mut pick: Option<Open> = None;
    ui.child_window("help topics")
        .size([width, 0.0])
        .border(true)
        .build(ui, || {
            if let Some((found, _)) = &searched {
                for f in found {
                    if ui.selectable_config(format!("{}##hit{}", f.name, f.topic)).build() {
                        pick = Some(Open::Topic(f.topic));
                    }
                }
                if found.is_empty() {
                    ui.text_disabled("no topic");
                }
                return;
            }
            let mut choose = None;
            for (n, topic) in TOPICS.iter().enumerate() {
                if ui
                    .selectable_config(topic.name)
                    .selected(n == chosen)
                    .build()
                {
                    choose = Some(n);
                }
            }
            for (n, &at) in offered.iter().enumerate() {
                let a = &editor.modes.available[at];
                if n == 0 {
                    ui.separator();
                }
                let label = format!("Mod: {}##mode{n}", a.spec.label);
                if ui
                    .selectable_config(label)
                    .selected(TOPICS.len() + n == chosen)
                    .build()
                {
                    choose = Some(TOPICS.len() + n);
                }
            }
            pick = choose.map(Open::Topic);
            ui.separator();
            if ui.button("Show the tour again") {
                editor.tour.restart();
            }
            if ui.is_item_hovered() {
                super::hint::tip(
                    ui,
                    "Three short notes: fly the camera, pick a face, save. They stop coming by themselves once you have been through them or asked not to see them again.",
                );
            }
        });
    ui.same_line();
    let steps =
        i32::from(ui.is_key_pressed(Key::DownArrow)) - i32::from(ui.is_key_pressed(Key::UpArrow));
    ui.child_window("help text").border(true).build(ui, || {
        if let Some((found, commands)) = &searched {
            if let Some(open) =
                results_ui(ui, &mut editor.help_search, found, commands, &words, steps)
            {
                pick = Some(open);
            }
            return;
        }
        let search = &mut editor.help_search;
        let marks: &[String] = if search.marked_topic == chosen {
            &search.marks
        } else {
            &[]
        };
        let marked = Marked {
            words: marks,
            target: search.target,
        };
        if let Some(topic) = TOPICS.get(chosen) {
            blocks_ui(ui, topic.blocks, &marked);
            if topic.name == COMMANDS_TOPIC_NAME {
                commands_table(ui, &marked);
            }
            if topic.name == KEYS_TOPIC_NAME {
                ui.text_disabled(format!(
                    "Flying speed now: {} units/s",
                    SPEEDS[editor.speed]
                ));
            }
        } else if let Some(a) = offered
            .get(chosen - TOPICS.len())
            .and_then(|&at| editor.modes.available.get(at))
        {
            mode_ui(ui, a);
        }
        // The scroll is asked of the frame the topic is drawn in.
        search.target = None;
    });
    if let Some(open) = pick {
        let search = &mut editor.help_search;
        let (topic, target) = match open {
            Open::Topic(n) => (n, None),
            Open::Paragraph(n, p) => (n, Some(HelpTarget::Paragraph(p))),
            Open::Command(cmd) => (
                TOPICS
                    .iter()
                    .position(|t| t.name == COMMANDS_TOPIC_NAME)
                    .unwrap_or(0),
                Some(HelpTarget::Command(cmd)),
            ),
        };
        editor.panels.help_topic = topic;
        if searched.is_some() {
            // The search is put away; the words stay marked in the topic opened.
            search.marks = words;
            search.marked_topic = topic;
            search.query.clear();
            search.chosen = 0;
        }
        search.target = target;
    }
}

/// The help window (F1): where it goes and what is in it.
pub(super) fn window(ui: &Ui, editor: &mut Editor, layout: &super::layout::Frame) {
    let mut open = true;
    let size = [
        (layout.width * 0.8).min(layout.scale * 760.0),
        layout.height * 0.8,
    ];
    let at = [
        (layout.width - size[0]) / 2.0,
        (layout.height - size[1]) / 2.0,
    ];
    let (at, size) = layout.first_of("help", at, size);
    let (at, put) = layout.place(&editor.panels.help_at, ui, at, Condition::Appearing);
    let (size, grown) = layout.sized(&editor.panels.help_at, size, Condition::Appearing);
    let drawn = ui
        .window("How to use the editor##edit_help")
        .opened(&mut open)
        .flags(editor.panels.help_at.flags())
        .size(size, grown)
        .position(at, put)
        .build(|| {
            editor.panels.help_at.track(ui);
            search_field(ui, &mut editor.help_search);
            topics_ui(ui, editor);
        });
    editor.panels.help_at.collapsed = drawn.is_none();
    if !open {
        editor.panels.help = false;
    }
}

/// The topic that explains the tool that is up (its place in the list), for F1 to open on.
pub(super) fn topic_of_tool(editor: &Editor) -> usize {
    use super::state::Tool;
    use rc2k_core::stage_edit::lines::Spec;
    let name = match editor.tool {
        Tool::Move => "Move",
        Tool::Face => "Add a face or a wall",
        Tool::Object => "New objects",
        Tool::Sculpt => "Sculpt the ground",
        Tool::Line => match super::lines::current(editor).map(|l| &l.spec) {
            Some(Spec::Road(_)) => "Lines: roads and junctions",
            Some(Spec::Wall(_)) => "Lines: walls and presets",
            _ => "Lines",
        },
        Tool::Mod => {
            // A mod's mode topics follow the editor's own.
            let open = editor.modes.open.as_ref().map(|m| m.spec.id.as_str());
            let offered = super::mod_ui::offered(editor);
            return offered
                .iter()
                .position(|&at| Some(editor.modes.available[at].spec.id.as_str()) == open)
                .map_or(0, |n| TOPICS.len() + n);
        }
    };
    TOPICS.iter().position(|t| t.name == name).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every paragraph written by hand, as the search reads them.
    fn written() -> Vec<String> {
        TOPICS
            .iter()
            .flat_map(|t| paragraph_texts(t.blocks))
            .map(|p| help_search::fold(&p))
            .collect()
    }

    #[test]
    fn every_command_is_written_up_with_its_key() {
        let text = written();
        let missing: Vec<String> = Cmd::all()
            .filter(|cmd| {
                let label = help_search::fold(cmd.label());
                let key = cmd.info().chord.map(|c| help_search::fold(&c.name()));
                !text.iter().any(|p| {
                    p.contains(&label) && key.as_ref().is_none_or(|k| p.contains(k.as_str()))
                })
            })
            .map(Cmd::label_with_key)
            .collect();
        assert!(
            missing.is_empty(),
            "commands no topic writes up (name and key in one paragraph): {missing:?}"
        );
    }

    #[test]
    fn the_topics_have_names_and_text() {
        for (n, topic) in TOPICS.iter().enumerate() {
            assert!(
                !topic.name.is_empty() && !topic.blocks.is_empty(),
                "topic {n}"
            );
            assert!(
                TOPICS[n + 1..].iter().all(|t| t.name != topic.name),
                "{} twice",
                topic.name
            );
        }
    }

    #[test]
    fn the_search_finds_extrude_and_the_knife() {
        for (word, command) in [("extrude", Cmd::Extrude), ("knife", Cmd::Knife)] {
            let words = help_search::query_words(word);
            let found = TOPICS.iter().any(|t| {
                let texts = paragraph_texts(t.blocks);
                let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
                help_search::topic_matches(t.name, &refs, &words)
            });
            assert!(found, "no topic has {word}");
            let all: Vec<Cmd> = Cmd::all().collect();
            let items: Vec<(String, String)> = all
                .iter()
                .map(|c| (c.label_with_key(), c.info().help.to_owned()))
                .collect();
            let hits = help_search::command_hits(&items, &words);
            assert_eq!(all[hits[0]], command);
        }
    }
}
