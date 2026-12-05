package net.minecraft.client.harness;

import java.util.Locale;
import net.minecraft.client.renderer.Atmosphere;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.storage.LevelData;

/** The world itself: creating and saving it, dimension, time, weather, ticking and spawning. */
final class WorldCommands {
    private static final String[] DIFFICULTIES = {"peaceful", "easy", "normal", "hard"};

    private WorldCommands() {
    }

    /** A value of the atmosphere for "atmosphere info": as it stands, and whether the harness is holding it. */
    private static String forced(float forced, float value) {
        return forced >= 0.0F ? String.format(Locale.ROOT, "%.2f (held)", forced) : String.format(Locale.ROOT, "%.2f", value);
    }

    /** Ticks into the day for a named time of day. */
    static long timeOfDay(Args a, String name) {
        switch (name.toLowerCase(Locale.ROOT)) {
            case "sunrise":
            case "dawn":
                return 23000L;
            case "day":
            case "morning":
                return 1000L;
            case "noon":
                return 6000L;
            case "sunset":
            case "dusk":
                return 12000L;
            case "night":
                return 14000L;
            case "midnight":
                return 18000L;
            default:
                throw a.bad("time of day (sunrise, day, noon, sunset, night, midnight) or a number of ticks", name);
        }
    }

    static void register(CommandRegistry r) {
        r.group("world");
        r.add("world",
            "[info | new [name] [seed] [flat|normal] [layers=<spec>] [keep] | save | dimension [nether|overworld]]",
            "Show the world, or start a new one (deleted first unless 'keep'): flat by default, layers like 1*7,59*1,3*3,1*2 meaning "
                + "count*block id from the bottom (bedrock, stone, dirt, grass). 'dimension' travels to the Nether and back.",
            (h, a, out) -> {
                String action = a.nextOr("info").toLowerCase(Locale.ROOT);
                switch (action) {
                    case "info":
                        a.end();
                        break;
                    case "new": {
                        boolean flat = h.config.flat;
                        if (a.flag("flat")) {
                            flat = true;
                        }

                        if (a.flag("normal")) {
                            flat = false;
                        }

                        boolean keep = a.flag("keep");
                        String layers = a.option("layers");
                        String name = a.hasNext() ? a.next("name") : h.config.worldName;
                        long seed = h.config.seed;
                        if (a.hasNext()) {
                            String s = a.next("seed");
                            try {
                                seed = Long.parseLong(s);
                            } catch (NumberFormatException e) {
                                // Text seeds work the way the create-world screen treats them.
                                seed = s.hashCode();
                            }
                        }

                        a.end();
                        h.createWorld(name, seed, flat, layers != null ? layers : h.config.flatLayers, !keep);
                        break;
                    }
                    case "save":
                        a.end();
                        h.level().save(true, null);
                        out.line("saved");
                        break;
                    case "dimension": {
                        String where = a.nextOr("toggle").toLowerCase(Locale.ROOT);
                        a.end();
                        int current = h.player().dimension;
                        int wanted;
                        if (where.equals("toggle")) {
                            wanted = current == -1 ? 0 : -1;
                        } else if (where.equals("nether") || where.equals("hell") || where.equals("-1")) {
                            wanted = -1;
                        } else if (where.equals("overworld") || where.equals("0")) {
                            wanted = 0;
                        } else {
                            throw a.bad("dimension (nether or overworld)", where);
                        }

                        if (wanted != current) {
                            h.unpinAll();
                            h.cameraToPlayer();
                            h.mc.toggleDimension();
                            h.applyDayTime();
                            h.setOriginToPlayer();
                        }

                        break;
                    }
                    default:
                        throw a.bad("world action", action);
                }

                info(h, out);
                return null;
            });
        r.add("time", "[set <ticks|sunrise|day|noon|sunset|night|midnight> | add <ticks> | freeze <on|off>]",
            "Show or change the time of day. It is frozen by default: the sun, sky and daylight hold still so shots match, while the world "
                + "clock that block updates, growth and redstone run on keeps going. Unfrozen, 'set' moves the clock (named times forward "
                + "to the next one), and turning the freeze off moves the clock forward to the time shown.",
            (h, a, out) -> {
                Level level = h.level();
                String action = a.nextOr("info").toLowerCase(Locale.ROOT);
                switch (action) {
                    case "info":
                        a.end();
                        break;
                    case "set": {
                        String v = a.next("time");
                        a.end();
                        Long ticks = null;
                        try {
                            ticks = Long.parseLong(v);
                        } catch (NumberFormatException e) {
                        }

                        if (h.timeFrozen) {
                            h.frozenDayTime = ticks != null ? ticks : timeOfDay(a, v);
                        } else {
                            level.setTime(ticks != null ? ticks : nextTime(level.getTime(), timeOfDay(a, v)));
                        }

                        break;
                    }
                    case "add": {
                        long ticks = a.nextInt("ticks");
                        a.end();
                        if (h.timeFrozen) {
                            h.frozenDayTime += ticks;
                        } else {
                            level.setTime(level.getTime() + ticks);
                        }

                        break;
                    }
                    case "freeze": {
                        boolean on = a.nextBool("on/off");
                        a.end();
                        if (on && !h.timeFrozen) {
                            h.frozenDayTime = level.getTime();
                        } else if (!on && h.timeFrozen) {
                            // Carry on from the time shown; the clock only ever moves forward, so pending block updates stay in order.
                            level.setTime(nextTime(level.getTime(), h.frozenDayTime % 24000L));
                        }

                        h.timeFrozen = on;
                        break;
                    }
                    default:
                        throw a.bad("time action", action);
                }

                h.applyDayTime();
                level.updateSkyDarken();
                long shown = h.getDayTime();
                out.printf(
                    "time of day %d (%s)%s, sky darkness %d; world clock %d (day %d)",
                    shown % 24000L,
                    describeTimeOfDay(shown % 24000L),
                    h.timeFrozen ? ", frozen" : "",
                    level.skyDarken,
                    level.getTime(),
                    level.getTime() / 24000L
                );
                return null;
            });
        r.add("clouds", "[on|off]", "Show whether clouds are drawn, or turn them on or off; 'reset' turns them back on.", (h, a, out) -> {
            if (a.hasNext()) {
                h.cloudsHidden = !a.nextBool("on or off");
                a.end();
            }

            out.line("clouds " + (h.cloudsHidden ? "off" : "on"));
            return null;
        });
        r.add("weather", "[clear|rain|thunder]", "Show or set the weather; it then stays that way.", (h, a, out) -> {
            Level level = h.level();
            if (a.hasNext()) {
                String w = a.next("weather").toLowerCase(Locale.ROOT);
                a.end();
                switch (w) {
                    case "clear":
                        TestHarness.setWeather(level, false, false);
                        break;
                    case "rain":
                    case "snow":
                        TestHarness.setWeather(level, true, false);
                        break;
                    case "thunder":
                    case "storm":
                        TestHarness.setWeather(level, true, true);
                        break;
                    default:
                        throw a.bad("weather (clear, rain or thunder)", w);
                }
            }

            out.line("weather " + (level.isThundering() ? "thunder" : level.isRaining() ? "rain" : "clear"));
            return null;
        });
        r.add("atmosphere", "[mist|aurora|wetness <0-1|auto> | meteor [seed] [progress] | reset]",
            "Show the weather and the sky, or hold part of it still for pictures: the morning mist, the aurora, how "
                + "wet the world still is after rain (the rainbow comes out as it dries), or a shooting star stopped part of its way "
                + "across the night sky (seed picks which, progress 0 to 1 how far along). 'reset' leaves them all to the weather.",
            (h, a, out) -> {
                Atmosphere atm = h.mc.gameRenderer.atmosphere;
                String action = a.nextOr("info").toLowerCase(Locale.ROOT);
                switch (action) {
                    case "info":
                        a.end();
                        break;
                    case "mist":
                    case "aurora":
                    case "wetness": {
                        String v = a.next(action + " (0 to 1, or auto)");
                        a.end();
                        float value;
                        if (v.equalsIgnoreCase("auto")) {
                            value = -1.0F;
                        } else {
                            try {
                                value = Float.parseFloat(v);
                            } catch (NumberFormatException e) {
                                throw a.bad(action + " (0 to 1, or auto)", v);
                            }

                            if (!(value >= 0.0F && value <= 1.0F)) {
                                throw a.bad(action + " (0 to 1, or auto)", v);
                            }
                        }

                        if (action.equals("mist")) {
                            atm.forcedMist = value;
                        } else if (action.equals("aurora")) {
                            atm.forcedAurora = value;
                        } else {
                            atm.forcedWetness = value;
                        }

                        atm.applyForced();
                        break;
                    }
                    case "meteor": {
                        long seed = a.hasNext() ? a.nextInt("seed") : 1L;
                        float progress = a.hasNext() ? a.nextFloat("progress") : 0.5F;
                        a.end();
                        if (!(progress >= 0.0F && progress <= 1.0F)) {
                            throw new HarnessException("Progress runs from 0 to 1");
                        }

                        Atmosphere.ShootingStar star = atm.addShootingStar(seed, progress);
                        // Where its head is, as a camera yaw and pitch, to point a picture at it.
                        float x = star.x + star.dx * star.age;
                        float y = star.y + star.dy * star.age;
                        float z = star.z + star.dz * star.age;
                        out.printf(
                            "shooting star at yaw %.1f, pitch %.1f",
                            Math.toDegrees(Math.atan2(-x, z)),
                            -Math.toDegrees(Math.atan2(y, Math.sqrt(x * x + z * z)))
                        );
                        break;
                    }
                    case "reset":
                        a.end();
                        atm.clearForced();
                        break;
                    default:
                        throw a.bad("atmosphere action (info, mist, aurora, wetness, meteor or reset)", action);
                }

                out.printf(
                    "mist %s, aurora %s, wetness %s, rainbow %.2f, moon phase %d, wind %.2f, sky darkness %.1f, shooting stars %d",
                    forced(atm.forcedMist, atm.mist),
                    forced(atm.forcedAurora, atm.aurora),
                    forced(atm.forcedWetness, atm.getWetness()),
                    atm.rainbow,
                    atm.moonPhase,
                    atm.windStrength,
                    atm.skyDarken,
                    atm.getShootingStars().size()
                );
                return null;
            });
        r.add("freeze", "<on|off>",
            "Stop the world: no entity movement or AI, block ticks, fluids, fire or particles. Rendering, commands and 'step' still work. "
                + "Freezing starts the animated textures (water, lava, fire, portals) over from the same frame and settles the weather and "
                + "light at once, so frozen pictures match between runs however long the world ran before.",
            (h, a, out) -> {
                boolean on = a.nextBool("on/off");
                a.end();
                if (on && !h.worldFrozen) {
                    // What a frozen world shows must not hang on when it froze: the animated textures start over from
                    // the same frame, and the weather and light settle now, as every frozen tick settles them, rather
                    // than at the next tick (a picture taken before it would keep the torch flicker of the moment).
                    h.restartAnimations();
                    h.mc.gameRenderer.atmosphere.settle();
                }

                h.worldFrozen = on;
                h.stepTicks = 0;
                out.line("world " + (h.worldFrozen ? "frozen" : "running"));
                return null;
            });
        r.add("step", "[ticks]", "Run a frozen world for a number of ticks (default 1), then freeze it again. In a running world, just waits.", (h, a, out) -> {
            int n = a.hasNext() ? a.nextInt("ticks") : 1;
            a.end();
            if (n < 1) {
                throw new HarnessException("Step at least one tick");
            }

            if (h.worldFrozen) {
                h.stepTicks = n;
                return (hh, o) -> hh.stepTicks <= 0 || !hh.worldFrozen;
            }

            final long until = h.ticks + n;
            return (hh, o) -> hh.ticks >= until;
        });
        r.add("spawning", "<on|off>", "Natural mob spawning (off by default, so only what tests spawn is there).", (h, a, out) -> {
            h.mobSpawning = a.nextBool("on/off");
            a.end();
            return null;
        });
        r.add("difficulty", "[peaceful|easy|normal|hard|0-3]", "Show or set the difficulty. Peaceful removes hostile mobs as soon as they tick.", (h, a, out) -> {
            if (a.hasNext()) {
                String v = a.next("difficulty").toLowerCase(Locale.ROOT);
                a.end();
                int d = -1;
                for (int i = 0; i < DIFFICULTIES.length; i++) {
                    if (DIFFICULTIES[i].equals(v) || Integer.toString(i).equals(v)) {
                        d = i;
                    }
                }

                if (d < 0) {
                    throw a.bad("difficulty", v);
                }

                h.mc.options.difficulty = d;
                h.mc.options.save();
                if (h.mc.level != null) {
                    h.mc.level.difficulty = d;
                }
            }

            out.line("difficulty " + DIFFICULTIES[h.mc.options.difficulty]);
            return null;
        });
        r.add("toasts", "<on|off>", "Show achievement pop-ups (off by default so they never cover a shot).", (h, a, out) -> {
            h.toasts = a.nextBool("on/off");
            a.end();
            return null;
        });
    }

    /** The first clock time at or after now that is the given number of ticks into a day. */
    static long nextTime(long now, long timeOfDay) {
        long time = now - now % 24000L + timeOfDay;
        return time < now ? time + 24000L : time;
    }

    static String describeTimeOfDay(long t) {
        if (t < 1000L || t >= 23000L) {
            return "sunrise";
        } else if (t < 5000L) {
            return "morning";
        } else if (t < 7000L) {
            return "noon";
        } else if (t < 11500L) {
            return "afternoon";
        } else if (t < 13500L) {
            return "sunset";
        } else if (t < 16000L) {
            return "evening";
        } else if (t < 20000L) {
            return "midnight";
        } else {
            return "late night";
        }
    }

    static void info(TestHarness h, Reply out) {
        Level level = h.level();
        LevelData data = level.getLevelData();
        out.printf(
            "world %s, seed %d, %s, dimension %s",
            data.getLevelName(),
            level.getSeed(),
            h.isWorldFlat() ? "flat overworld" : "normal overworld",
            level.dimension.getClass().getSimpleName()
        );
        out.printf(
            "time of day %d%s, clock %d, weather %s, difficulty %s, ticking %s, mob spawning %s",
            h.getDayTime() % 24000L,
            h.timeFrozen ? " (frozen)" : "",
            level.getTime(),
            level.isThundering() ? "thunder" : level.isRaining() ? "rain" : "clear",
            DIFFICULTIES[h.mc.options.difficulty],
            h.worldFrozen ? "frozen" : "on",
            h.mobSpawning ? "on" : "off"
        );
        out.printf(
            "spawn point %d %d %d, %d entities, %d tile entities, %d light updates queued",
            data.getXSpawn(),
            data.getYSpawn(),
            data.getZSpawn(),
            level.entities.size(),
            level.tileEntityList.size(),
            level.getPendingLightUpdates()
        );
        out.line("chunks: " + level.gatherChunkSourceStats());
        int[] o = h.getOrigin();
        out.printf("origin %d %d %d", o[0], o[1], o[2]);
    }
}
