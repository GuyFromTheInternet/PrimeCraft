package net.minecraft.world.level;

import java.util.HashSet;
import java.util.List;
import java.util.Set;
import net.minecraft.Pos;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.MobCategory;
import net.minecraft.world.entity.animal.Sheep;
import net.minecraft.world.entity.monster.Skeleton;
import net.minecraft.world.entity.monster.Spider;
import net.minecraft.world.entity.monster.Zombie;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.biome.Biome;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.pathfinder.Node;
import net.minecraft.world.level.pathfinder.Path;
import net.minecraft.world.level.pathfinder.PathFinder;
import net.minecraft.world.level.tile.BedTile;
import util.Mth;

public final class MobSpawner {
    private static Set<ChunkPos> chunksToPoll = new HashSet<>();
    protected static final Class[] bedEnemies = new Class[]{Spider.class, Zombie.class, Skeleton.class};

    protected static TilePos getRandomPosWithin(Level level, int xo, int zo) {
        int x = xo + level.random.nextInt(16);
        int y = level.random.nextInt(128);
        int z = zo + level.random.nextInt(16);
        return new TilePos(x, y, z);
    }

    public static final int tick(Level level, boolean spawnEnemies, boolean spawnFriendlies) {
        if (!spawnEnemies && !spawnFriendlies) {
            return 0;
        }

        chunksToPoll.clear();

        for (int i = 0; i < level.players.size(); i++) {
            Player p = level.players.get(i);
            int xx = Mth.floor(p.x / 16.0);
            int zz = Mth.floor(p.z / 16.0);
            byte r = 8;

            for (int j = -r; j <= r; j++) {
                for (int k = -r; k <= r; k++) {
                    chunksToPoll.add(new ChunkPos(j + xx, k + zz));
                }
            }
        }

        int count = 0;
        Pos spawnPos = level.getSharedSpawnPos();

        for (MobCategory mobCategory : MobCategory.values()) {
            if ((!mobCategory.isFriendly() || spawnFriendlies)
                && (mobCategory.isFriendly() || spawnEnemies)
                && level.countInstanceOf(mobCategory.getBaseClass()) <= mobCategory.getMaxInstancesPerChunk() * chunksToPoll.size() / 256) {
                label130:
                for (ChunkPos cp : chunksToPoll) {
                    Biome biome = level.getBiomeSource().getBiome(cp);
                    List<Biome.MobSpawnerData> mobs = biome.getMobs(mobCategory);
                    if (mobs != null && !mobs.isEmpty()) {
                        int total = 0;

                        for (Biome.MobSpawnerData mobSpawnerData : mobs) {
                            total += mobSpawnerData.randomWeight;
                        }

                        int numMobs = level.random.nextInt(total);
                        Biome.MobSpawnerData mobSpawnerData = mobs.get(0);

                        for (Biome.MobSpawnerData mobSpawnerData2 : mobs) {
                            numMobs -= mobSpawnerData2.randomWeight;
                            if (numMobs < 0) {
                                mobSpawnerData = mobSpawnerData2;
                                break;
                            }
                        }

                        TilePos start = getRandomPosWithin(level, cp.x * 16, cp.z * 16);
                        int xStart = start.x;
                        int yStart = start.y;
                        int zStart = start.z;
                        if (!level.isSolidTile(xStart, yStart, zStart) && level.getMaterial(xStart, yStart, zStart) == mobCategory.getSpawnPositionMaterial()) {
                            int clusterSize = 0;

                            for (int dd = 0; dd < 3; dd++) {
                                int x = xStart;
                                int y = yStart;
                                int z = zStart;
                                byte ss = 6;

                                for (int ll = 0; ll < 4; ll++) {
                                    x += level.random.nextInt(ss) - level.random.nextInt(ss);
                                    y += level.random.nextInt(1) - level.random.nextInt(1);
                                    z += level.random.nextInt(ss) - level.random.nextInt(ss);
                                    if (isSpawnPositionOk(mobCategory, level, x, y, z)) {
                                        float xx = x + 0.5F;
                                        float yy = y;
                                        float zz = z + 0.5F;
                                        if (level.getNearestPlayer(xx, yy, zz, 24.0) == null) {
                                            float xd = xx - spawnPos.x;
                                            float yd = yy - spawnPos.y;
                                            float zd = zz - spawnPos.z;
                                            float sd = xd * xd + yd * yd + zd * zd;
                                            if (!(sd < 576.0F)) {
                                                Mob tmp;
                                                try {
                                                    tmp = (Mob)mobSpawnerData.mobClass.getConstructor(Level.class).newInstance(level);
                                                } catch (Exception sw) {
                                                    sw.printStackTrace();
                                                    return count;
                                                }

                                                tmp.moveTo(xx, yy, zz, level.random.nextFloat() * 360.0F, 0.0F);
                                                if (tmp.canSpawn()) {
                                                    clusterSize++;
                                                    level.addEntity(tmp);
                                                    finalizeMobSettings(tmp, level, xx, yy, zz);
                                                    if (clusterSize >= tmp.getMaxSpawnClusterSize()) {
                                                        continue label130;
                                                    }
                                                }

                                                count += clusterSize;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        return count;
    }

    private static boolean isSpawnPositionOk(MobCategory category, Level level, int x, int y, int z) {
        return category.getSpawnPositionMaterial() == Material.water
            ? level.getMaterial(x, y, z).isLiquid() && !level.isSolidTile(x, y + 1, z)
            : level.isSolidTile(x, y - 1, z) && !level.isSolidTile(x, y, z) && !level.getMaterial(x, y, z).isLiquid() && !level.isSolidTile(x, y + 1, z);
    }

    private static void finalizeMobSettings(Mob mob, Level level, float xx, float yy, float zz) {
        if (mob instanceof Spider && level.random.nextInt(100) == 0) {
            Skeleton e = new Skeleton(level);
            e.moveTo(xx, yy, zz, mob.yRot, 0.0F);
            level.addEntity(e);
            e.ride(mob);
        } else if (mob instanceof Sheep) {
            ((Sheep)mob).setColor(Sheep.getSheepColor(level.random));
        }
    }

    public static boolean spawnNearSleepers(Level level, List<Player> players) {
        boolean result = false;
        PathFinder pathFinder = new PathFinder(level);

        for (Player player : players) {
            Class[] enemies = bedEnemies;
            if (enemies != null && enemies.length != 0) {
                boolean spawned = false;

                for (int i = 0; i < 20 && !spawned; i++) {
                    int x = Mth.floor(player.x) + level.random.nextInt(32) - level.random.nextInt(32);
                    int z = Mth.floor(player.z) + level.random.nextInt(32) - level.random.nextInt(32);
                    int y0 = Mth.floor(player.y) + level.random.nextInt(16) - level.random.nextInt(16);
                    if (y0 < 1) {
                        y0 = 1;
                    } else if (y0 > 128) {
                        y0 = 128;
                    }

                    int type = level.random.nextInt(enemies.length);
                    int y = y0;

                    while (y > 2 && !level.isSolidTile(x, y - 1, z)) {
                        y--;
                    }

                    while (!isSpawnPositionOk(MobCategory.monster, level, x, y, z) && y < y0 + 16 && y < 128) {
                        y++;
                    }

                    if (y < y0 + 16 && y < 128) {
                        float xx = x + 0.5F;
                        float yy = y;
                        float zz = z + 0.5F;

                        Mob mob;
                        try {
                            mob = (Mob)enemies[type].getConstructor(Level.class).newInstance(level);
                        } catch (Exception e) {
                            e.printStackTrace();
                            return result;
                        }

                        mob.moveTo(xx, yy, zz, level.random.nextFloat() * 360.0F, 0.0F);
                        if (mob.canSpawn()) {
                            Path path = pathFinder.findPath(mob, player, 32.0F);
                            if (path != null && path.length > 1) {
                                Node fstNode = path.last();
                                if (Math.abs(fstNode.x - player.x) < 1.5 && Math.abs(fstNode.z - player.z) < 1.5 && Math.abs(fstNode.y - player.y) < 1.5) {
                                    Pos pos = BedTile.findStandUpPosition(level, Mth.floor(player.x), Mth.floor(player.y), Mth.floor(player.z), 1);
                                    if (pos == null) {
                                        pos = new Pos(x, y + 1, z);
                                    }

                                    mob.moveTo(pos.x + 0.5F, pos.y, pos.z + 0.5F, 0.0F, 0.0F);
                                    level.addEntity(mob);
                                    finalizeMobSettings(mob, level, pos.x + 0.5F, pos.y, pos.z + 0.5F);
                                    player.stopSleepInBed(true, false, false);
                                    mob.playAmbientSound();
                                    result = true;
                                    spawned = true;
                                }
                            }
                        }
                    }
                }
            }
        }

        return result;
    }
}
