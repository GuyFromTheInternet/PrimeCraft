package net.minecraft.world.level.tile;

import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.client.renderer.texture.Icon;
import java.util.Random;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.entity.FurnaceTileEntity;
import net.minecraft.world.level.tile.entity.TileEntity;
import util.Mth;

public class FurnaceTile extends EntityTile {
    private Random random = new Random();
    private final boolean lit;
    private static boolean noDrop = false;

    protected FurnaceTile(int id, boolean lit) {
        super(id, Material.stone);
        this.lit = lit;
        // A lit furnace's light comes out of the fire in its front only.
        facedLight[id] = lit;
    }

    private Icon iconTop;
    private Icon iconFront;
    private Icon iconFrontUnlit;

    public void registerIcons(IconRegister register) {
        this.icon = register.registerIcon(this.getTextureName() + "_side");
        this.iconTop = register.registerIcon(this.getTextureName() + "_top");
        this.iconFrontUnlit = register.registerIcon(this.getTextureName() + "_front_off");
        this.iconFront = this.lit ? register.registerIcon(this.getTextureName() + "_front_on") : this.iconFrontUnlit;
    }

    public int getResource(int data, Random random) {
        return Tile.furnace.id;
    }

    public void onPlace(Level level, int x, int y, int z) {
        super.onPlace(level, x, y, z);
        this.recalcLockDir(level, x, y, z);
    }

    private void recalcLockDir(Level level, int x, int y, int z) {
        if (!level.isOnline) {
            int n = level.getTile(x, y, z - 1);
            int s = level.getTile(x, y, z + 1);
            int w = level.getTile(x - 1, y, z);
            int e = level.getTile(x + 1, y, z);
            byte lockDir = 3;
            if (Tile.solid[n] && !Tile.solid[s]) {
                lockDir = 3;
            }

            if (Tile.solid[s] && !Tile.solid[n]) {
                lockDir = 2;
            }

            if (Tile.solid[w] && !Tile.solid[e]) {
                lockDir = 5;
            }

            if (Tile.solid[e] && !Tile.solid[w]) {
                lockDir = 4;
            }

            level.setData(x, y, z, lockDir);
        }
    }

    public Icon getTexture(LevelSource level, int x, int y, int z, int face) {
        if (face == 1) {
            return this.iconTop;
        } else if (face == 0) {
            return this.iconTop;
        } else {
            int lockDir = level.getData(x, y, z);
            if (face != lockDir) {
                return this.icon;
            } else {
                return this.iconFront;
            }
        }
    }

    /** Only the fire in a lit furnace's front glows. */
    public int getGlow(LevelSource level, int x, int y, int z, int face) {
        return this.lit && this.getTexture(level, x, y, z, face) == this.iconFront ? lightEmission[this.id] : 0;
    }

    /** A furnace drawn as an item shows its cold front, so nothing of it glows. */
    public int getItemGlow(int face, int data) {
        return 0;
    }

    public void animateTick(Level level, int xt, int yt, int zt, Random random) {
        if (this.lit) {
            int dir = level.getData(xt, yt, zt);
            float x = xt + 0.5F;
            float y = yt + 0.0F + random.nextFloat() * 6.0F / 16.0F;
            float z = zt + 0.5F;
            float r = 0.52F;
            float ss = random.nextFloat() * 0.6F - 0.3F;
            if (dir == 4) {
                level.addParticle("smoke", x - r, y, z + ss, 0.0, 0.0, 0.0);
                level.addParticle("flame", x - r, y, z + ss, 0.0, 0.0, 0.0);
            } else if (dir == 5) {
                level.addParticle("smoke", x + r, y, z + ss, 0.0, 0.0, 0.0);
                level.addParticle("flame", x + r, y, z + ss, 0.0, 0.0, 0.0);
            } else if (dir == 2) {
                level.addParticle("smoke", x + ss, y, z - r, 0.0, 0.0, 0.0);
                level.addParticle("flame", x + ss, y, z - r, 0.0, 0.0, 0.0);
            } else if (dir == 3) {
                level.addParticle("smoke", x + ss, y, z + r, 0.0, 0.0, 0.0);
                level.addParticle("flame", x + ss, y, z + r, 0.0, 0.0, 0.0);
            }
        }
    }

    public Icon getTexture(int face) {
        if (face == 1) {
            return this.iconTop;
        } else if (face == 0) {
            return this.iconTop;
        } else {
            return face == 3 ? this.iconFrontUnlit : this.icon;
        }
    }

    public boolean use(Level level, int x, int y, int z, Player player) {
        if (level.isOnline) {
            return true;
        }

        FurnaceTileEntity furnace = (FurnaceTileEntity)level.getTileEntity(x, y, z);
        player.openFurnace(furnace);
        return true;
    }

    public static void setLit(boolean lit, Level level, int x, int y, int z) {
        int data = level.getData(x, y, z);
        TileEntity te = level.getTileEntity(x, y, z);
        noDrop = true;
        if (lit) {
            level.setTile(x, y, z, Tile.furnace_lit.id);
        } else {
            level.setTile(x, y, z, Tile.furnace.id);
        }

        noDrop = false;
        level.setData(x, y, z, data);
        te.clearRemoved();
        level.setTileEntity(x, y, z, te);
    }

    protected TileEntity newTileEntity() {
        return new FurnaceTileEntity();
    }

    public void setPlacedBy(Level level, int x, int y, int z, Mob by) {
        int dir = Mth.floor(by.yRot * 4.0F / 360.0F + 0.5) & 3;
        if (dir == 0) {
            level.setData(x, y, z, 2);
        }

        if (dir == 1) {
            level.setData(x, y, z, 5);
        }

        if (dir == 2) {
            level.setData(x, y, z, 3);
        }

        if (dir == 3) {
            level.setData(x, y, z, 4);
        }
    }

    public void onRemove(Level level, int x, int y, int z) {
        if (!noDrop) {
            FurnaceTileEntity container = (FurnaceTileEntity)level.getTileEntity(x, y, z);

            for (int i = 0; i < container.getContainerSize(); i++) {
                ItemInstance item = container.getItem(i);
                if (item != null) {
                    float xo = this.random.nextFloat() * 0.8F + 0.1F;
                    float yo = this.random.nextFloat() * 0.8F + 0.1F;
                    float zo = this.random.nextFloat() * 0.8F + 0.1F;

                    while (item.count > 0) {
                        int count = this.random.nextInt(21) + 10;
                        if (count > item.count) {
                            count = item.count;
                        }

                        item.count -= count;
                        ItemEntity itemEntity = new ItemEntity(level, x + xo, y + yo, z + zo, new ItemInstance(item.id, count, item.getAuxValue()));
                        float pow = 0.05F;
                        itemEntity.xd = (float)this.random.nextGaussian() * pow;
                        itemEntity.yd = (float)this.random.nextGaussian() * pow + 0.2F;
                        itemEntity.zd = (float)this.random.nextGaussian() * pow;
                        level.addEntity(itemEntity);
                    }
                }
            }
        }

        super.onRemove(level, x, y, z);
    }
}
