package net.minecraft.world.level.tile;

import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.client.renderer.texture.Icon;
import java.util.Random;
import net.minecraft.world.CompoundContainer;
import net.minecraft.world.Container;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.entity.ChestTileEntity;
import net.minecraft.world.level.tile.entity.TileEntity;

public class ChestTile extends EntityTile {
    private Random random = new Random();

    protected ChestTile(int id) {
        super(id, Material.wood);
    }

    private Icon iconTop;
    private Icon iconFront;
    private Icon iconDoubleFrontLeft;
    private Icon iconDoubleFrontRight;
    private Icon iconDoubleBackLeft;
    private Icon iconDoubleBackRight;

    public void registerIcons(IconRegister register) {
        this.icon = register.registerIcon(this.getTextureName() + "_side");
        this.iconTop = register.registerIcon(this.getTextureName() + "_top");
        this.iconFront = register.registerIcon(this.getTextureName() + "_front");
        this.iconDoubleFrontLeft = register.registerIcon(this.getTextureName() + "_double_front_left");
        this.iconDoubleFrontRight = register.registerIcon(this.getTextureName() + "_double_front_right");
        this.iconDoubleBackLeft = register.registerIcon(this.getTextureName() + "_double_back_left");
        this.iconDoubleBackRight = register.registerIcon(this.getTextureName() + "_double_back_right");
    }

    /** One half of the long side of a double chest; {@code left} is the half drawn on the left as seen from that side. */
    private Icon getDoubleIcon(boolean front, boolean left) {
        if (front) {
            return left ? this.iconDoubleFrontLeft : this.iconDoubleFrontRight;
        } else {
            return left ? this.iconDoubleBackLeft : this.iconDoubleBackRight;
        }
    }

    public Icon getTexture(LevelSource level, int x, int y, int z, int face) {
        if (face == 1) {
            return this.iconTop;
        }

        if (face == 0) {
            return this.iconTop;
        }

        int tile = level.getTile(x, y, z - 1);
        int s = level.getTile(x, y, z + 1);
        int w = level.getTile(x - 1, y, z);
        int e = level.getTile(x + 1, y, z);
        if (tile != this.id && s != this.id) {
            if (w != this.id && e != this.id) {
                byte facing = 3;
                if (Tile.solid[tile] && !Tile.solid[s]) {
                    facing = 3;
                }

                if (Tile.solid[s] && !Tile.solid[tile]) {
                    facing = 2;
                }

                if (Tile.solid[w] && !Tile.solid[e]) {
                    facing = 5;
                }

                if (Tile.solid[e] && !Tile.solid[w]) {
                    facing = 4;
                }

                return face == facing ? this.iconFront : this.icon;
            } else if (face != 4 && face != 5) {
                int offs = 0;
                if (w == this.id) {
                    offs = -1;
                }

                int n2 = level.getTile(w == this.id ? x - 1 : x + 1, y, z - 1);
                int s2 = level.getTile(w == this.id ? x - 1 : x + 1, y, z + 1);
                if (face == 3) {
                    offs = -1 - offs;
                }

                byte facing = 3;
                if ((Tile.solid[tile] || Tile.solid[n2]) && !Tile.solid[s] && !Tile.solid[s2]) {
                    facing = 3;
                }

                if ((Tile.solid[s] || Tile.solid[s2]) && !Tile.solid[tile] && !Tile.solid[n2]) {
                    facing = 2;
                }

                return this.getDoubleIcon(face == facing, offs == -1);
            } else {
                return this.icon;
            }
        } else if (face != 2 && face != 3) {
            int offs = 0;
            if (tile == this.id) {
                offs = -1;
            }

            int w2 = level.getTile(x - 1, y, tile == this.id ? z - 1 : z + 1);
            int e2 = level.getTile(x + 1, y, tile == this.id ? z - 1 : z + 1);
            if (face == 4) {
                offs = -1 - offs;
            }

            byte facing = 5;
            if ((Tile.solid[w] || Tile.solid[w2]) && !Tile.solid[e] && !Tile.solid[e2]) {
                facing = 5;
            }

            if ((Tile.solid[e] || Tile.solid[e2]) && !Tile.solid[w] && !Tile.solid[w2]) {
                facing = 4;
            }

            return this.getDoubleIcon(face == facing, offs == -1);
        } else {
            return this.icon;
        }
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

    public boolean mayPlace(Level level, int x, int y, int z) {
        int chestCount = 0;
        if (level.getTile(x - 1, y, z) == this.id) {
            chestCount++;
        }

        if (level.getTile(x + 1, y, z) == this.id) {
            chestCount++;
        }

        if (level.getTile(x, y, z - 1) == this.id) {
            chestCount++;
        }

        if (level.getTile(x, y, z + 1) == this.id) {
            chestCount++;
        }

        if (chestCount > 1) {
            return false;
        } else if (this.isFullChest(level, x - 1, y, z)) {
            return false;
        } else if (this.isFullChest(level, x + 1, y, z)) {
            return false;
        } else {
            return this.isFullChest(level, x, y, z - 1) ? false : !this.isFullChest(level, x, y, z + 1);
        }
    }

    private boolean isFullChest(Level level, int x, int y, int z) {
        if (level.getTile(x, y, z) != this.id) {
            return false;
        } else if (level.getTile(x - 1, y, z) == this.id) {
            return true;
        } else if (level.getTile(x + 1, y, z) == this.id) {
            return true;
        } else {
            return level.getTile(x, y, z - 1) == this.id ? true : level.getTile(x, y, z + 1) == this.id;
        }
    }

    public void onRemove(Level level, int x, int y, int z) {
        ChestTileEntity container = (ChestTileEntity)level.getTileEntity(x, y, z);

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

    public boolean use(Level level, int x, int y, int z, Player player) {
        Container container = (ChestTileEntity)level.getTileEntity(x, y, z);
        if (level.isSolidTile(x, y + 1, z)) {
            return true;
        }

        if (level.getTile(x - 1, y, z) == this.id && level.isSolidTile(x - 1, y + 1, z)) {
            return true;
        }

        if (level.getTile(x + 1, y, z) == this.id && level.isSolidTile(x + 1, y + 1, z)) {
            return true;
        }

        if (level.getTile(x, y, z - 1) == this.id && level.isSolidTile(x, y + 1, z - 1)) {
            return true;
        }

        if (level.getTile(x, y, z + 1) == this.id && level.isSolidTile(x, y + 1, z + 1)) {
            return true;
        }

        if (level.getTile(x - 1, y, z) == this.id) {
            container = new CompoundContainer("Large chest", (ChestTileEntity)level.getTileEntity(x - 1, y, z), container);
        }

        if (level.getTile(x + 1, y, z) == this.id) {
            container = new CompoundContainer("Large chest", container, (ChestTileEntity)level.getTileEntity(x + 1, y, z));
        }

        if (level.getTile(x, y, z - 1) == this.id) {
            container = new CompoundContainer("Large chest", (ChestTileEntity)level.getTileEntity(x, y, z - 1), container);
        }

        if (level.getTile(x, y, z + 1) == this.id) {
            container = new CompoundContainer("Large chest", container, (ChestTileEntity)level.getTileEntity(x, y, z + 1));
        }

        if (level.isOnline) {
            return true;
        }

        player.openContainer(container);
        return true;
    }

    protected TileEntity newTileEntity() {
        return new ChestTileEntity();
    }
}
