package net.minecraft.client.harness;

import java.util.Locale;
import net.minecraft.client.renderer.StarField;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.level.Level;

/** The night sky: finding the deep sky's objects (and any place among the stars) and turning the camera to them. */
final class SkyCommands {
    private SkyCommands() {
    }

    static void register(CommandRegistry r) {
        r.add("sky", "<name | ra dec> [best] [fov <degrees>]",
            "Turn the camera to a deep sky object by any of its names (M31, NGC 224, C14, 'Andromeda Galaxy'; spaces as _ or quoted) or to a "
                + "right ascension (hours) and declination (degrees), from where the camera is, and say where it stands in the sky. 'best' "
                + "first sets the frozen time to when it stands highest at night (the sun 25 degrees or more below the horizon), on the first "
                + "moonless night of the year from today on that it is as high as it gets on one. "
                + "'fov' narrows the view to look closely.",
            (h, a, out) -> {
                Level level = h.level();
                String first = a.next("name or right ascension");
                double ra;
                double dec;
                String label;
                Double asNumber = number(first);
                if (asNumber != null) {
                    ra = asNumber * 15.0;
                    dec = a.nextDouble("declination");
                    label = String.format(Locale.ROOT, "RA %.3fh Dec %.2f", asNumber, dec);
                } else {
                    Object[] found = StarField.findDeepSky(first.replace('_', ' '));
                    if (found == null) {
                        throw new HarnessException("No deep sky object called '" + first + "'");
                    }

                    ra = (Double)found[2];
                    dec = (Double)found[3];
                    label = String.format(
                        Locale.ROOT, "%s, %s, magnitude %.1f, %.2f degrees long%s", found[0], found[1], (Double)found[5], (Double)found[4],
                        (Boolean)found[6] ? "" : " (drawn in a bigger object's picture)"
                    );
                }

                boolean best = false;
                float fov = -1.0F;
                while (a.hasNext()) {
                    String word = a.next("option").toLowerCase(Locale.ROOT);
                    if (word.equals("best")) {
                        best = true;
                    } else if (word.equals("fov")) {
                        fov = a.nextFloat("degrees");
                    } else {
                        throw a.bad("'best' or 'fov <degrees>'", word);
                    }
                }

                long year = StarField.YEAR_DAYS * 24000L;
                if (best) {
                    // The first night without a moon (the new moon, every eighth night), from today on, in which it
                    // stands within a degree of as high as it gets on such nights.
                    long day = h.getDayTime() / 24000L * 24000L;
                    double top = -2.0;
                    for (long t = day; t < day + year; t += 100L) {
                        float turn = level.dimension.getTimeOfDay(t, 0.0F) * 360.0F;
                        if (Math.cos(Math.toRadians(turn)) <= -0.42 && t / 24000L % 8L == 4L) {
                            top = Math.max(top, StarField.skyDirection(ra, dec, turn, (float)(t % year) / year * 360.0F)[1]);
                        }
                    }

                    for (long t = day; t < day + year; t += 100L) {
                        float turn = level.dimension.getTimeOfDay(t, 0.0F) * 360.0F;
                        if (Math.cos(Math.toRadians(turn)) <= -0.42 && t / 24000L % 8L == 4L
                            && StarField.skyDirection(ra, dec, turn, (float)(t % year) / year * 360.0F)[1] >= Math.sin(Math.asin(top) - Math.toRadians(1.0))) {
                            day = t / 24000L * 24000L;
                            break;
                        }
                    }

                    long bestTime = -1L;
                    double highest = -2.0;
                    for (long t = day + 12000L; t < day + 24000L; t += 20L) {
                        float turn = level.dimension.getTimeOfDay(t, 0.0F) * 360.0F;
                        if (Math.cos(Math.toRadians(turn)) > -0.42) {
                            continue;
                        }

                        double[] d = StarField.skyDirection(ra, dec, turn, (float)(t % year) / year * 360.0F);
                        if (d[1] > highest) {
                            highest = d[1];
                            bestTime = t;
                        }
                    }

                    if (bestTime >= 0L) {
                        if (!h.timeFrozen) {
                            throw new HarnessException("'best' needs the time frozen ('time freeze on')");
                        }

                        h.frozenDayTime = bestTime;
                        h.applyDayTime();
                        level.updateSkyDarken();
                    }
                }

                long now = h.getDayTime();
                float turn = level.dimension.getTimeOfDay(now, 0.0F) * 360.0F;
                double[] d = StarField.skyDirection(ra, dec, turn, (float)(now % year) / year * 360.0F);
                Mob eye = h.mc.cameraTargetPlayer;
                double x = eye.x;
                double y = eye.y;
                double z = eye.z;
                float[] angles = TestHarness.lookAngles(x, y, z, x + d[0], y + d[1], z + d[2]);
                h.placeCamera(x, y, z, angles[0], angles[1]);
                if (fov > 0.0F) {
                    h.mc.gameRenderer.fovOverride = fov;
                }

                double elevation = Math.toDegrees(Math.asin(Math.max(-1.0, Math.min(1.0, d[1]))));
                // Which way north is on the screen, for setting a photo of the same place beside the shot: the way to a
                // point a little north, against the screen's right (forward x up) and up (right x forward).
                double[] n = StarField.skyDirection(ra, Math.min(dec + 0.01, 89.999), turn, (float)(now % year) / year * 360.0F);
                double[] right = {-d[2], 0.0, d[0]};
                double rl = Math.sqrt(right[0] * right[0] + right[2] * right[2]);
                double[] up = {right[1] * d[2] - right[2] * d[1], right[2] * d[0] - right[0] * d[2], right[0] * d[1] - right[1] * d[0]};
                double nx = (n[0] - d[0]) * right[0] + (n[2] - d[2]) * right[2];
                double ny = (n[0] - d[0]) * up[0] + (n[1] - d[1]) * up[1] + (n[2] - d[2]) * up[2];
                double north = rl < 1.0E-6 ? 0.0 : Math.toDegrees(Math.atan2(nx / rl, ny / rl));
                out.line(label);
                out.printf(
                    "time of day %d (day %d): %.1f degrees %s the horizon, looking yaw %.1f pitch %.1f%s; north %.1f degrees clockwise from up",
                    now % 24000L,
                    now / 24000L,
                    Math.abs(elevation),
                    elevation >= 0.0 ? "above" : "below",
                    angles[0],
                    angles[1],
                    fov > 0.0F ? String.format(Locale.ROOT, ", field of view %.1f", fov) : "",
                    north
                );
                return null;
            });
    }

    private static Double number(String s) {
        try {
            return Double.parseDouble(s);
        } catch (NumberFormatException e) {
            return null;
        }
    }
}
