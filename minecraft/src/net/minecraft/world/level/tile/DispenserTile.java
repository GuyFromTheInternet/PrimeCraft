package net.minecraft.world.level.tile;

import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.client.renderer.texture.Icon;
import java.util.Random;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.entity.projectile.Arrow;
import net.minecraft.world.entity.projectile.Snowball;
import net.minecraft.world.entity.projectile.ThrownEgg;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.entity.DispenserTileEntity;
import net.minecraft.world.level.tile.entity.TileEntity;
import util.Mth;

public class DispenserTile extends EntityTile {
    private Random random = new Random();

    protected DispenserTile(int id) {
        super(id, Material.stone);
    }

    private Icon iconTop;
    private Icon iconFront;

    /** The dispenser's casing is the furnace's; only its front is its own. */
    public void registerIcons(IconRegister register) {
        this.icon = register.registerIcon("furnace_side");
        this.iconTop = register.registerIcon("furnace_top");
        this.iconFront = register.registerIcon(this.getTextureName() + "_front");
    }

    public int getTickDelay() {
        return 4;
    }

    public int getResource(int data, Random random) {
        return Tile.dispenser.id;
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
        }

        if (face == 0) {
            return this.iconTop;
        }

        int lockDir = level.getData(x, y, z);
        return face != lockDir ? this.icon : this.iconFront;
    }

    public Icon getTexture(int face) {
        if (face == 1) {
            return this.iconTop;
        } else if (face == 0) {
            return this.iconTop;
        } else {
            return face == 3 ? this.iconFront : this.icon;
        }
    }

    public boolean use(Level level, int x, int y, int z, Player player) {
        if (level.isOnline) {
            return true;
        }

        DispenserTileEntity furnace = (DispenserTileEntity)level.getTileEntity(x, y, z);
        player.openTrap(furnace);
        return true;
    }

    private void fireArrow(Level level, int x, int y, int z, Random random) {
        int data = level.getData(x, y, z);
        byte xd = 0;
        byte zd = 0;
        if (data == 3) {
            zd = 1;
        } else if (data == 2) {
            zd = -1;
        } else if (data == 5) {
            xd = 1;
        } else {
            xd = -1;
        }

        DispenserTileEntity trap = (DispenserTileEntity)level.getTileEntity(x, y, z);
        ItemInstance item = trap.removeRandomItem();
        double xp = x + xd * 0.6 + 0.5;
        double yp = y + 0.5;
        double zp = z + zd * 0.6 + 0.5;
        if (item == null) {
            level.levelEvent(1001, x, y, z, 0);
        } else {
            if (item.id == Item.arrow.id) {
                Arrow arrow = new Arrow(level, xp, yp, zp);
                arrow.shoot(xd, 0.1F, zd, 1.1F, 6.0F);
                arrow.playerArrow = true;
                level.addEntity(arrow);
                level.levelEvent(1002, x, y, z, 0);
            } else if (item.id == Item.egg.id) {
                ThrownEgg e = new ThrownEgg(level, xp, yp, zp);
                e.shoot(xd, 0.1F, zd, 1.1F, 6.0F);
                level.addEntity(e);
                level.levelEvent(1002, x, y, z, 0);
            } else if (item.id == Item.snowBall.id) {
                Snowball e = new Snowball(level, xp, yp, zp);
                e.shoot(xd, 0.1F, zd, 1.1F, 6.0F);
                level.addEntity(e);
                level.levelEvent(1002, x, y, z, 0);
            } else {
                ItemEntity itemEntity = new ItemEntity(level, xp, yp - 0.3, zp, item);
                double pow = random.nextDouble() * 0.1 + 0.2;
                itemEntity.xd = xd * pow;
                itemEntity.yd = 0.2F;
                itemEntity.zd = zd * pow;
                itemEntity.xd = itemEntity.xd + random.nextGaussian() * 0.0075F * 6.0;
                itemEntity.yd = itemEntity.yd + random.nextGaussian() * 0.0075F * 6.0;
                itemEntity.zd = itemEntity.zd + random.nextGaussian() * 0.0075F * 6.0;
                level.addEntity(itemEntity);
                level.levelEvent(1000, x, y, z, 0);
            }

            level.levelEvent(2000, x, y, z, xd + 1 + (zd + 1) * 3);
        }
    }

    public void neighborChanged(Level level, int x, int y, int z, int type) {
        if (type > 0 && Tile.tiles[type].isSignalSource()) {
            boolean signal = level.hasNeighborSignal(x, y, z) || level.hasNeighborSignal(x, y + 1, z);
            if (signal) {
                level.addToTickNextTick(x, y, z, this.id, this.getTickDelay());
            }
        }
    }

    public void tick(Level level, int x, int y, int z, Random random) {
        if (level.hasNeighborSignal(x, y, z) || level.hasNeighborSignal(x, y + 1, z)) {
            this.fireArrow(level, x, y, z, random);
        }
    }

    protected TileEntity newTileEntity() {
        return new DispenserTileEntity();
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
        DispenserTileEntity container = (DispenserTileEntity)level.getTileEntity(x, y, z);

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

        super.onRemove(level, x, y, z);
    }
}
