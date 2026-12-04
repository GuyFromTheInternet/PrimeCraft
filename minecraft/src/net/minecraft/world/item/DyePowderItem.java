package net.minecraft.world.item;

import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.animal.Sheep;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.ClothTile;
import net.minecraft.world.level.tile.CropTile;
import net.minecraft.world.level.tile.Sapling;
import net.minecraft.world.level.tile.Tile;

public class DyePowderItem extends Item {
    public static final String[] COLOR_DESCS = new String[]{
        "black", "red", "green", "brown", "blue", "purple", "cyan", "silver", "gray", "pink", "lime", "yellow", "lightBlue", "magenta", "orange", "white"
    };
    public static final int[] COLOR_RGB = new int[]{
        1973019, 11743532, 3887386, 5320730, 2437522, 8073150, 2651799, 2651799, 4408131, 14188952, 4312372, 14602026, 6719955, 12801229, 15435844, 15790320
    };

    public DyePowderItem(int id) {
        super(id);
        this.setStackedByData(true);
        this.setMaxDamage(0);
    }

    /** Texture name suffixes, one per colour, in aux value order. */
    private static final String[] TEXTURE_COLORS = new String[]{
        "black", "red", "green", "brown", "blue", "purple", "cyan", "silver", "gray", "pink", "lime", "yellow", "light_blue", "magenta", "orange", "white"
    };
    private final Icon[] icons = new Icon[16];

    public void registerIcons(IconRegister register) {
        for (int i = 0; i < this.icons.length; i++) {
            this.icons[i] = register.registerIcon(this.getTextureName() + "_" + TEXTURE_COLORS[i]);
        }

        this.icon = this.icons[0];
    }

    public Icon getIcon(int itemAuxValue) {
        return this.icons[itemAuxValue & 15];
    }

    public String getDescriptionId(ItemInstance itemInstance) {
        return super.getDescriptionId() + "." + COLOR_DESCS[itemInstance.getAuxValue()];
    }

    public boolean useOn(ItemInstance itemInstance, Player player, Level level, int x, int y, int z, int face) {
        if (itemInstance.getAuxValue() == 15) {
            int tile = level.getTile(x, y, z);
            if (tile == Tile.sapling.id) {
                if (!level.isOnline) {
                    ((Sapling)Tile.sapling).growTree(level, x, y, z, level.random);
                    itemInstance.count--;
                }

                return true;
            }

            if (tile == Tile.crops.id) {
                if (!level.isOnline) {
                    ((CropTile)Tile.crops).growCropsToMax(level, x, y, z);
                    itemInstance.count--;
                }

                return true;
            }

            if (tile == Tile.grass.id) {
                if (!level.isOnline) {
                    itemInstance.count--;

                    label53:
                    for (int j = 0; j < 128; j++) {
                        int xx = x;
                        int yy = y + 1;
                        int zz = z;

                        for (int i = 0; i < j / 16; i++) {
                            xx += random.nextInt(3) - 1;
                            yy += (random.nextInt(3) - 1) * random.nextInt(3) / 2;
                            zz += random.nextInt(3) - 1;
                            if (level.getTile(xx, yy - 1, zz) != Tile.grass.id || level.isSolidTile(xx, yy, zz)) {
                                continue label53;
                            }
                        }

                        if (level.getTile(xx, yy, zz) == 0) {
                            if (random.nextInt(10) != 0) {
                                level.setTileAndData(xx, yy, zz, Tile.tallgrass.id, 1);
                            } else if (random.nextInt(3) != 0) {
                                level.setTile(xx, yy, zz, Tile.flower.id);
                            } else {
                                level.setTile(xx, yy, zz, Tile.rose.id);
                            }
                        }
                    }
                }

                return true;
            }
        }

        return false;
    }

    public void interactEnemy(ItemInstance itemInstance, Mob mob) {
        if (mob instanceof Sheep) {
            Sheep sheep = (Sheep)mob;
            int newColor = ClothTile.getTileDataForItemAuxValue(itemInstance.getAuxValue());
            if (!sheep.isSheared() && sheep.getColor() != newColor) {
                sheep.setColor(newColor);
                itemInstance.count--;
            }
        }
    }
}
