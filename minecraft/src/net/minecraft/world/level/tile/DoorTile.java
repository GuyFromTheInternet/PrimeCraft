package net.minecraft.world.level.tile;

import net.minecraft.client.renderer.texture.FlippedIcon;
import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.client.renderer.texture.Icon;
import java.util.Random;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.HitResult;
import net.minecraft.world.phys.Vec3;

public class DoorTile extends Tile {
    protected DoorTile(int id, Material material) {
        super(id, material);
        float r = 0.5F;
        float h = 1.0F;
        this.setShape(0.5F - r, 0.0F, 0.5F - r, 0.5F + r, h, 0.5F + r);
    }

    private Icon iconUpper;
    private Icon iconLowerFlipped;
    private Icon iconUpperFlipped;

    public void registerIcons(IconRegister register) {
        this.icon = register.registerIcon(this.getTextureName() + "_lower");
        this.iconUpper = register.registerIcon(this.getTextureName() + "_upper");
        this.iconLowerFlipped = new FlippedIcon(this.icon, true, false);
        this.iconUpperFlipped = new FlippedIcon(this.iconUpper, true, false);
    }

    public Icon getTexture(int face, int data) {
        if (face != 0 && face != 1) {
            int dir = this.getDir(data);
            if ((dir == 0 || dir == 2) ^ face <= 3) {
                return this.icon;
            }

            int t = dir / 2 + (face & 1 ^ dir);
            t += (data & 4) / 4;
            boolean upper = (data & 8) != 0;
            if ((t & 1) != 0) {
                return upper ? this.iconUpperFlipped : this.iconLowerFlipped;
            }

            return upper ? this.iconUpper : this.icon;
        } else {
            return this.icon;
        }
    }

    public boolean isSolidRender() {
        return false;
    }

    public boolean isCubeShaped() {
        return false;
    }

    public int getRenderShape() {
        return 7;
    }

    public AABB getTileAABB(Level level, int x, int y, int z) {
        this.updateShape(level, x, y, z);
        return super.getTileAABB(level, x, y, z);
    }

    public AABB getAABB(Level level, int x, int y, int z) {
        this.updateShape(level, x, y, z);
        return super.getAABB(level, x, y, z);
    }

    public void updateShape(LevelSource level, int x, int y, int z) {
        this.setShape(this.getDir(level.getData(x, y, z)));
    }

    public void setShape(int compositeData) {
        float r = 0.1875F;
        this.setShape(0.0F, 0.0F, 0.0F, 1.0F, 2.0F, 1.0F);
        if (compositeData == 0) {
            this.setShape(0.0F, 0.0F, 0.0F, 1.0F, 1.0F, r);
        }

        if (compositeData == 1) {
            this.setShape(1.0F - r, 0.0F, 0.0F, 1.0F, 1.0F, 1.0F);
        }

        if (compositeData == 2) {
            this.setShape(0.0F, 0.0F, 1.0F - r, 1.0F, 1.0F, 1.0F);
        }

        if (compositeData == 3) {
            this.setShape(0.0F, 0.0F, 0.0F, r, 1.0F, 1.0F);
        }
    }

    public void attack(Level level, int x, int y, int z, Player player) {
        this.use(level, x, y, z, player);
    }

    public boolean use(Level level, int x, int y, int z, Player player) {
        if (this.material == Material.metal) {
            return true;
        }

        int compositeData = level.getData(x, y, z);
        if ((compositeData & 8) != 0) {
            if (level.getTile(x, y - 1, z) == this.id) {
                this.use(level, x, y - 1, z, player);
            }

            return true;
        } else {
            if (level.getTile(x, y + 1, z) == this.id) {
                level.setData(x, y + 1, z, (compositeData ^ 4) + 8);
            }

            level.setData(x, y, z, compositeData ^ 4);
            level.setTilesDirty(x, y - 1, z, x, y, z);
            level.levelEvent(player, 1003, x, y, z, 0);
            return true;
        }
    }

    public void setOpen(Level level, int x, int y, int z, boolean shouldOpen) {
        int compositeData = level.getData(x, y, z);
        if ((compositeData & 8) != 0) {
            if (level.getTile(x, y - 1, z) == this.id) {
                this.setOpen(level, x, y - 1, z, shouldOpen);
            }
        } else {
            boolean spawn = (level.getData(x, y, z) & 4) > 0;
            if (spawn != shouldOpen) {
                if (level.getTile(x, y + 1, z) == this.id) {
                    level.setData(x, y + 1, z, (compositeData ^ 4) + 8);
                }

                level.setData(x, y, z, compositeData ^ 4);
                level.setTilesDirty(x, y - 1, z, x, y, z);
                level.levelEvent(null, 1003, x, y, z, 0);
            }
        }
    }

    public void neighborChanged(Level level, int x, int y, int z, int type) {
        int data = level.getData(x, y, z);
        if ((data & 8) != 0) {
            if (level.getTile(x, y - 1, z) != this.id) {
                level.setTile(x, y, z, 0);
            }

            if (type > 0 && Tile.tiles[type].isSignalSource()) {
                this.neighborChanged(level, x, y - 1, z, type);
            }
        } else {
            boolean spawn = false;
            if (level.getTile(x, y + 1, z) != this.id) {
                level.setTile(x, y, z, 0);
                spawn = true;
            }

            if (!level.isSolidTile(x, y - 1, z)) {
                level.setTile(x, y, z, 0);
                spawn = true;
                if (level.getTile(x, y + 1, z) == this.id) {
                    level.setTile(x, y + 1, z, 0);
                }
            }

            if (spawn) {
                if (!level.isOnline) {
                    this.spawnResources(level, x, y, z, data);
                }
            } else if (type > 0 && Tile.tiles[type].isSignalSource()) {
                boolean signal = level.hasNeighborSignal(x, y, z) || level.hasNeighborSignal(x, y + 1, z);
                this.setOpen(level, x, y, z, signal);
            }
        }
    }

    public int getResource(int data, Random random) {
        if ((data & 8) != 0) {
            return 0;
        } else {
            return this.material == Material.metal ? Item.door_iron.id : Item.door_wood.id;
        }
    }

    public HitResult clip(Level level, int xt, int yt, int zt, Vec3 a, Vec3 b) {
        this.updateShape(level, xt, yt, zt);
        return super.clip(level, xt, yt, zt, a, b);
    }

    public int getDir(int data) {
        return (data & 4) == 0 ? data - 1 & 3 : data & 3;
    }

    public boolean mayPlace(Level level, int x, int y, int z) {
        return y >= 127 ? false : level.isSolidTile(x, y - 1, z) && super.mayPlace(level, x, y, z) && super.mayPlace(level, x, y + 1, z);
    }

    public static boolean isOpen(int data) {
        return (data & 4) != 0;
    }

    public int getPistonReaction() {
        return 1;
    }
}
