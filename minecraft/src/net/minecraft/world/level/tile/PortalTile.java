package net.minecraft.world.level.tile;

import java.util.Random;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.phys.AABB;

public class PortalTile extends HalfTransparentTile {
    public PortalTile(int id) {
        super(id, Material.portal, false);
    }

    public AABB getAABB(Level level, int x, int y, int z) {
        return null;
    }

    public void updateShape(LevelSource level, int x, int y, int z) {
        if (level.getTile(x - 1, y, z) != this.id && level.getTile(x + 1, y, z) != this.id) {
            float xr = 0.125F;
            float zr = 0.5F;
            this.setShape(0.5F - xr, 0.0F, 0.5F - zr, 0.5F + xr, 1.0F, 0.5F + zr);
        } else {
            float xr = 0.5F;
            float zr = 0.125F;
            this.setShape(0.5F - xr, 0.0F, 0.5F - zr, 0.5F + xr, 1.0F, 0.5F + zr);
        }
    }

    public boolean isSolidRender() {
        return false;
    }

    public boolean isCubeShaped() {
        return false;
    }

    public boolean trySpawnPortal(Level level, int x, int y, int z) {
        byte xd = 0;
        byte zd = 0;
        if (level.getTile(x - 1, y, z) == Tile.obsidian.id || level.getTile(x + 1, y, z) == Tile.obsidian.id) {
            xd = 1;
        }

        if (level.getTile(x, y, z - 1) == Tile.obsidian.id || level.getTile(x, y, z + 1) == Tile.obsidian.id) {
            zd = 1;
        }

        if (xd == zd) {
            return false;
        }

        if (level.getTile(x - xd, y, z - zd) == 0) {
            x -= xd;
            z -= zd;
        }

        for (int i = -1; i <= 2; i++) {
            for (int j = -1; j <= 3; j++) {
                boolean edge = i == -1 || i == 2 || j == -1 || j == 3;
                if (i != -1 && i != 2 || j != -1 && j != 3) {
                    int tile = level.getTile(x + xd * i, y + j, z + zd * i);
                    if (edge) {
                        if (tile != Tile.obsidian.id) {
                            return false;
                        }
                    } else if (tile != 0 && tile != Tile.fire.id) {
                        return false;
                    }
                }
            }
        }

        level.noNeighborUpdate = true;

        for (int i = 0; i < 2; i++) {
            for (int j = 0; j < 3; j++) {
                level.setTile(x + xd * i, y + j, z + zd * i, Tile.portalTile.id);
            }
        }

        level.noNeighborUpdate = false;
        return true;
    }

    public void neighborChanged(Level level, int x, int y, int z, int type) {
        byte xd = 0;
        byte zd = 1;
        if (level.getTile(x - 1, y, z) == this.id || level.getTile(x + 1, y, z) == this.id) {
            xd = 1;
            zd = 0;
        }

        int yBottom = y;

        while (level.getTile(x, yBottom - 1, z) == this.id) {
            yBottom--;
        }

        if (level.getTile(x, yBottom - 1, z) != Tile.obsidian.id) {
            level.setTile(x, y, z, 0);
        } else {
            int height = 1;

            while (height < 4 && level.getTile(x, yBottom + height, z) == this.id) {
                height++;
            }

            if (height == 3 && level.getTile(x, yBottom + height, z) == Tile.obsidian.id) {
                boolean we = level.getTile(x - 1, y, z) == this.id || level.getTile(x + 1, y, z) == this.id;
                boolean ns = level.getTile(x, y, z - 1) == this.id || level.getTile(x, y, z + 1) == this.id;
                if (we && ns) {
                    level.setTile(x, y, z, 0);
                } else if ((level.getTile(x + xd, y, z + zd) != Tile.obsidian.id || level.getTile(x - xd, y, z - zd) != this.id)
                    && (level.getTile(x - xd, y, z - zd) != Tile.obsidian.id || level.getTile(x + xd, y, z + zd) != this.id)) {
                    level.setTile(x, y, z, 0);
                }
            } else {
                level.setTile(x, y, z, 0);
            }
        }
    }

    public boolean shouldRenderFace(LevelSource level, int x, int y, int z, int face) {
        if (level.getTile(x, y, z) == this.id) {
            return false;
        } else {
            boolean w = level.getTile(x - 1, y, z) == this.id && level.getTile(x - 2, y, z) != this.id;
            boolean e = level.getTile(x + 1, y, z) == this.id && level.getTile(x + 2, y, z) != this.id;
            boolean n = level.getTile(x, y, z - 1) == this.id && level.getTile(x, y, z - 2) != this.id;
            boolean s = level.getTile(x, y, z + 1) == this.id && level.getTile(x, y, z + 2) != this.id;
            boolean we = w || e;
            boolean ns = n || s;
            if (we && face == 4) {
                return true;
            } else if (we && face == 5) {
                return true;
            } else {
                return ns && face == 2 ? true : ns && face == 3;
            }
        }
    }

    public int getResourceCount(Random random) {
        return 0;
    }

    public int getRenderLayer() {
        return 1;
    }

    public void entityInside(Level level, int x, int y, int z, Entity entity) {
        if (entity.riding == null && entity.rider == null) {
            entity.handleInsidePortal();
        }
    }

    public void animateTick(Level level, int x, int y, int z, Random random) {
        if (random.nextInt(100) == 0) {
            level.playSound(x + 0.5, y + 0.5, z + 0.5, "portal.portal", 1.0F, random.nextFloat() * 0.4F + 0.8F);
        }

        for (int i = 0; i < 4; i++) {
            double xp = x + random.nextFloat();
            double yp = y + random.nextFloat();
            double zp = z + random.nextFloat();
            double xd = 0.0;
            double yd = 0.0;
            double zd = 0.0;
            int flip = random.nextInt(2) * 2 - 1;
            xd = (random.nextFloat() - 0.5) * 0.5;
            yd = (random.nextFloat() - 0.5) * 0.5;
            zd = (random.nextFloat() - 0.5) * 0.5;
            if (level.getTile(x - 1, y, z) != this.id && level.getTile(x + 1, y, z) != this.id) {
                xp = x + 0.5 + 0.25 * flip;
                xd = random.nextFloat() * 2.0F * flip;
            } else {
                zp = z + 0.5 + 0.25 * flip;
                zd = random.nextFloat() * 2.0F * flip;
            }

            level.addParticle("portal", xp, yp, zp, xd, yd, zd);
        }
    }
}
