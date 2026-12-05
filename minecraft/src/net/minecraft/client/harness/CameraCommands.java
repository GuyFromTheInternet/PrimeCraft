package net.minecraft.client.harness;

import java.util.LinkedHashMap;
import java.util.Locale;
import java.util.Map;
import net.minecraft.client.Options;
import net.minecraft.client.locale.Language;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.level.Level;
import net.minecraft.world.phys.HitResult;

/** Where the view is, how it looks, and what it points at. */
final class CameraCommands {
    private CameraCommands() {
    }

    static void register(CommandRegistry r) {
        r.group("camera and view");
        r.add("camera",
            "[info | player | set <x> <y> <z> <yaw> <pitch> | lookat <x> <y> <z> <tx> <ty> <tz> | orbit <cx> <cy> <cz> <distance> <yaw> <pitch> | "
                + "move <dx> <dy> <dz> | turn <dyaw> <dpitch>]",
            "Free camera, independent of the player (who then shows up in shots). Positions are the eye itself. yaw 0 looks south (+z), 90 west, "
                + "180 north, 270 east; pitch 90 looks straight down. 'orbit' circles a point looking at it. 'player' returns to the player's eyes.",
            (h, a, out) -> {
                String action = a.nextOr("info").toLowerCase(Locale.ROOT);
                switch (action) {
                    case "info":
                        a.end();
                        break;
                    case "player":
                        a.end();
                        h.cameraToPlayer();
                        break;
                    case "set": {
                        double[] p = a.nextPos();
                        float yaw = a.nextFloat("yaw");
                        float pitch = a.nextFloat("pitch");
                        a.end();
                        h.placeCamera(p[0], p[1], p[2], yaw, pitch);
                        break;
                    }
                    case "lookat": {
                        double[] p = a.nextPos();
                        double[] t = a.nextPos();
                        a.end();
                        float[] angles = TestHarness.lookAngles(p[0], p[1], p[2], t[0], t[1], t[2]);
                        h.placeCamera(p[0], p[1], p[2], angles[0], angles[1]);
                        break;
                    }
                    case "orbit": {
                        double[] c = a.nextPos();
                        double distance = a.nextDouble("distance");
                        float yaw = a.nextFloat("yaw");
                        float pitch = a.nextFloat("pitch");
                        a.end();
                        double[] v = viewVector(yaw, pitch);
                        h.placeCamera(c[0] - v[0] * distance, c[1] - v[1] * distance, c[2] - v[2] * distance, yaw, pitch);
                        break;
                    }
                    case "move":
                    case "turn": {
                        Mob view = h.isCameraDetached() ? h.getCamera() : h.player();
                        double x = view.x;
                        double y = view.y;
                        double z = view.z;
                        float yaw = view.yRot;
                        float pitch = view.xRot;
                        if (action.equals("move")) {
                            x += a.nextDouble("dx");
                            y += a.nextDouble("dy");
                            z += a.nextDouble("dz");
                        } else {
                            yaw += a.nextFloat("dyaw");
                            pitch += a.nextFloat("dpitch");
                        }

                        a.end();
                        h.placeCamera(x, y, z, yaw, pitch);
                        break;
                    }
                    default:
                        throw a.bad("camera action", action);
                }

                Mob view = h.mc.cameraTargetPlayer;
                if (view == null) {
                    out.line("no camera (no world)");
                    return null;
                }

                out.printf(
                    "camera %s: eye %.2f %.2f %.2f, yaw %.1f, pitch %.1f, fov %s%s",
                    h.isCameraDetached() ? "free" : "player",
                    view.x,
                    view.y,
                    view.z,
                    view.yRot,
                    view.xRot,
                    h.mc.gameRenderer.fovOverride > 0.0F ? TestHarness.f2(h.mc.gameRenderer.fovOverride) : "default (70)",
                    h.mc.options.thirdPersonView ? ", third person" : ""
                );
                if (h.isCameraDetached() && h.mc.player != null) {
                    double dx = view.x - h.mc.player.x;
                    double dz = view.z - h.mc.player.z;
                    if (dx * dx + dz * dz > 160.0 * 160.0) {
                        out.line("warning: more than 160 blocks from the player; chunks there may not be loaded or ticking");
                    }
                }

                return null;
            });
        r.add("fov", "<degrees>|default",
            "Set the vertical field of view (the game uses 70). The first-person hand is drawn with the same projection, so it grows "
                + "and shrinks with the view, as it does in the game under water.",
            (h, a, out) -> {
                String v = a.next("degrees");
                a.end();
                if (v.equalsIgnoreCase("default")) {
                    h.mc.gameRenderer.fovOverride = 0.0F;
                } else {
                    float fov;
                    try {
                        fov = Float.parseFloat(v);
                    } catch (NumberFormatException e) {
                        throw a.bad("field of view", v);
                    }

                    if (fov < 1.0F || fov > 170.0F) {
                        throw new HarnessException("The field of view must be between 1 and 170 degrees");
                    }

                    h.mc.gameRenderer.fovOverride = fov;
                }

                out.line("fov " + (h.mc.gameRenderer.fovOverride > 0.0F ? TestHarness.f2(h.mc.gameRenderer.fovOverride) : "default"));
                return null;
            });
        r.add("thirdperson", "<on|off>", "Third-person view (F5) of whatever the camera follows.", (h, a, out) -> {
            h.mc.options.thirdPersonView = a.nextBool("on/off");
            a.end();
            return null;
        });
        r.add("hud", "<on|off>", "Show or hide the HUD and hand (F1).", (h, a, out) -> {
            h.mc.options.hideGui = !a.nextBool("on/off");
            a.end();
            return null;
        });
        r.add("debug", "<on|off>", "The F3 debug overlay.", (h, a, out) -> {
            h.mc.options.renderDebug = a.nextBool("on/off");
            a.end();
            return null;
        });
        r.add("resolution", "[<width> <height>]", "Show or change the render size in pixels (and so the screenshot size and GUI scale).", (h, a, out) -> {
            if (a.hasNext()) {
                int w = a.nextInt("width");
                int ht = a.nextInt("height");
                a.end();
                h.setResolution(w, ht);
                if (!h.isOffscreen()) {
                    out.line("resizing the window; it takes effect over the next frames");
                }
            }

            out.printf("resolution %dx%d", h.mc.width, h.mc.height);
            return null;
        });
        r.add("option", "[<name> <value>]",
            "List the video/game options, or set one by name: music, sound, sensitivity, invertmouse, renderdistance (0 far .. 3 tiny), viewbobbing, "
                + "anaglyph, framerate (0 max, 1 balanced, 2 power saver), vsync, difficulty (0-3), graphics (fancy/fast), "
                + "ao (smooth lighting), brightness (0 to 1), bloom, anisotropy (0 off, 2, 4 or 8), guiscale (0 auto, 1-3), smoothcamera, "
                + "lightpollution (1 none .. 9 city centre, the Bortle scale; eased in), language (en_US, ru_RU).",
            (h, a, out) -> {
                Options o = h.mc.options;
                if (a.hasNext()) {
                    String name = a.next("name");
                    String value = a.next("value");
                    a.end();
                    setOption(h, a, name, value);
                }

                out.printf(
                    "music %.2f, sound %.2f, sensitivity %.2f, invertmouse %s, renderdistance %d, viewbobbing %s, anaglyph %s",
                    o.music,
                    o.sound,
                    o.sensitivity,
                    o.invertYMouse,
                    o.viewDistance,
                    o.bobView,
                    o.anaglyph3d
                );
                out.printf(
                    "framerate %d, vsync %s, difficulty %d, graphics %s, ao %s, brightness %.2f, bloom %s, anisotropy %d, guiscale %d, smoothcamera %s",
                    o.fpsLimit,
                    o.vsync,
                    o.difficulty,
                    o.fancyGraphics ? "fancy" : "fast",
                    o.ambientOcclusion,
                    o.gamma,
                    o.bloom,
                    o.anisotropy == 0 ? 0 : 1 << o.anisotropy,
                    o.guiScale,
                    o.smoothCamera
                );
                out.printf("lightpollution %d", o.lightPollution);
                return null;
            });
        r.add("target", "", "What the crosshair is on: a block (with the face) or an entity, as the game's own picking sees it.", (h, a, out) -> {
            a.end();
            h.level();
            h.mc.gameRenderer.pick(1.0F);
            describeTarget(h, out, "");
            return null;
        });
    }

    /** The direction yaw and pitch look along, as the game computes it. */
    static double[] viewVector(float yaw, float pitch) {
        double yr = Math.toRadians(yaw);
        double xr = Math.toRadians(pitch);
        return new double[]{-Math.sin(yr) * Math.cos(xr), -Math.sin(xr), Math.cos(yr) * Math.cos(xr)};
    }

    static void describeTarget(TestHarness h, Reply out, String prefix) {
        HitResult hit = h.mc.hitResult;
        if (hit == null) {
            out.line(prefix + "target: nothing");
        } else if (hit.type == HitResult.Type.ENTITY) {
            out.line(prefix + "target: entity " + TestHarness.describe(hit.entity));
        } else {
            Level level = h.level();
            out.printf(
                "%starget: block %d %d %d (%s), face %s, hit at %.3f %.3f %.3f",
                prefix,
                hit.x,
                hit.y,
                hit.z,
                BlockCommands.describeShort(level, hit.x, hit.y, hit.z),
                BlockCommands.faceName(hit.f),
                hit.pos.x,
                hit.pos.y,
                hit.pos.z
            );
        }
    }

    private static void setOption(TestHarness h, Args a, String name, String value) {
        Options o = h.mc.options;
        switch (Registries.key(name)) {
            case "music":
                o.set(Options.Option.MUSIC, parseFloat(a, name, value));
                return;
            case "sound":
                o.set(Options.Option.SOUND, parseFloat(a, name, value));
                return;
            case "sensitivity":
                o.set(Options.Option.SENSITIVITY, parseFloat(a, name, value));
                return;
            case "invertmouse":
                toggleTo(o, Options.Option.INVERT_MOUSE, a.parseBool(value, name));
                return;
            case "viewbobbing":
            case "bobview":
                toggleTo(o, Options.Option.VIEW_BOBBING, a.parseBool(value, name));
                return;
            case "anaglyph":
                toggleTo(o, Options.Option.ANAGLYPH, a.parseBool(value, name));
                return;
            case "ao":
            case "ambientocclusion":
            case "smoothlighting":
                toggleTo(o, Options.Option.AMBIENT_OCCLUSION, a.parseBool(value, name));
                return;
            case "brightness":
            case "gamma":
                o.set(Options.Option.GAMMA, parseFloat(a, name, value));
                return;
            case "bloom":
                toggleTo(o, Options.Option.BLOOM, a.parseBool(value, name));
                return;
            case "vsync":
                toggleTo(o, Options.Option.VSYNC, a.parseBool(value, name));
                return;
            case "anisotropy":
            case "anisotropicfiltering": {
                int bit;
                switch (value) {
                    case "0":
                    case "off":
                        bit = 0;
                        break;
                    case "2":
                        bit = 1;
                        break;
                    case "4":
                        bit = 2;
                        break;
                    case "8":
                        bit = 3;
                        break;
                    default:
                        throw a.bad("anisotropy (0 or off, 2, 4 or 8)", value);
                }

                if (o.anisotropy != bit) {
                    o.toggle(Options.Option.ANISOTROPY, (bit - o.anisotropy + 4) % 4);
                }

                return;
            }
            case "graphics": {
                boolean fancy;
                if (value.equalsIgnoreCase("fancy")) {
                    fancy = true;
                } else if (value.equalsIgnoreCase("fast")) {
                    fancy = false;
                } else {
                    throw a.bad("graphics (fancy or fast)", value);
                }

                if (o.fancyGraphics != fancy) {
                    o.toggle(Options.Option.GRAPHICS, 1);
                }

                return;
            }
            case "renderdistance":
            case "viewdistance": {
                int v = range(a, name, value, 0, 3);
                o.toggle(Options.Option.RENDER_DISTANCE, v - o.viewDistance);
                return;
            }
            case "guiscale": {
                int v = range(a, name, value, 0, 3);
                o.toggle(Options.Option.GUI_SCALE, v - o.guiScale);
                if (h.mc.screen != null) {
                    h.mc.resize(h.mc.width, h.mc.height);
                }

                return;
            }
            case "framerate":
            case "fpslimit": {
                int v = range(a, name, value, 0, 2);
                o.fpsLimit = v;
                o.save();
                return;
            }
            case "difficulty": {
                int v = range(a, name, value, 0, 3);
                o.toggle(Options.Option.DIFFICULTY, v - o.difficulty);
                return;
            }
            case "smoothcamera":
                o.smoothCamera = a.parseBool(value, name);
                return;
            case "lightpollution":
            case "bortle": {
                int v = range(a, name, value, 1, 9);
                o.set(Options.Option.LIGHT_POLLUTION, (v - 1) / 8.0F);
                o.save();
                return;
            }
            case "language": {
                // As the language screen does it; the open screen is laid out again in the new language.
                if (!Language.getInstance().getLanguages().containsKey(value)) {
                    throw new HarnessException("Unknown language '" + value + "'; there are " + Language.getInstance().getLanguages().keySet());
                }

                Language.getInstance().setLanguage(value);
                o.language = Language.getInstance().getLanguage();
                o.save();
                if (h.mc.screen != null) {
                    h.mc.resize(h.mc.width, h.mc.height);
                }

                return;
            }
            default:
                throw new HarnessException("Unknown option '" + name + "'; 'help option' lists them");
        }
    }

    /** The current value of every option that 'option' sets, by the names and in the form it takes them back. */
    static Map<String, String> optionValues(Options o) {
        Map<String, String> values = new LinkedHashMap<>();
        values.put("music", Float.toString(o.music));
        values.put("sound", Float.toString(o.sound));
        values.put("sensitivity", Float.toString(o.sensitivity));
        values.put("invertmouse", Boolean.toString(o.invertYMouse));
        values.put("renderdistance", Integer.toString(o.viewDistance));
        values.put("viewbobbing", Boolean.toString(o.bobView));
        values.put("anaglyph", Boolean.toString(o.anaglyph3d));
        values.put("framerate", Integer.toString(o.fpsLimit));
        values.put("vsync", Boolean.toString(o.vsync));
        values.put("difficulty", Integer.toString(o.difficulty));
        values.put("graphics", o.fancyGraphics ? "fancy" : "fast");
        values.put("ao", Boolean.toString(o.ambientOcclusion));
        values.put("brightness", Float.toString(o.gamma));
        values.put("bloom", Boolean.toString(o.bloom));
        values.put("anisotropy", Integer.toString(o.anisotropy == 0 ? 0 : 1 << o.anisotropy));
        values.put("guiscale", Integer.toString(o.guiScale));
        values.put("smoothcamera", Boolean.toString(o.smoothCamera));
        values.put("lightpollution", Integer.toString(o.lightPollution));
        values.put("language", o.language);
        return values;
    }

    /** Sets options back to values taken by optionValues, the same way the 'option' command sets them. */
    static void restoreOptions(TestHarness h, Map<String, String> values) {
        Args a = Args.parse("", h);
        for (Map.Entry<String, String> e : values.entrySet()) {
            setOption(h, a, e.getKey(), e.getValue());
        }
    }

    private static void toggleTo(Options o, Options.Option option, boolean value) {
        if (o.getBooleanValue(option) != value) {
            o.toggle(option, 1);
        }
    }

    private static float parseFloat(Args a, String name, String value) {
        try {
            return Math.max(0.0F, Math.min(1.0F, Float.parseFloat(value)));
        } catch (NumberFormatException e) {
            throw a.bad(name + " (0 to 1)", value);
        }
    }

    private static int range(Args a, String name, String value, int min, int max) {
        try {
            int v = Integer.parseInt(value);
            if (v >= min && v <= max) {
                return v;
            }
        } catch (NumberFormatException e) {
        }

        throw a.bad(name + " (" + min + " to " + max + ")", value);
    }
}
