package net.minecraft.world.item;

import net.minecraft.world.entity.animal.Cow;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.phys.HitResult;
import net.minecraft.world.phys.Vec3;
import util.Mth;

public class BucketItem extends Item {
    private int content;

    public BucketItem(int id, int content) {
        super(id);
        this.maxStackSize = 1;
        this.content = content;
    }

    public ItemInstance use(ItemInstance instance, Level level, Player player) {
        float a = 1.0F;
        float xRot = player.xRotO + (player.xRot - player.xRotO) * a;
        float yRot = player.yRotO + (player.yRot - player.yRotO) * a;
        double x = player.xo + (player.x - player.xo) * a;
        double y = player.yo + (player.y - player.yo) * a + 1.62 - player.heightOffset;
        double z = player.zo + (player.z - player.zo) * a;
        Vec3 from = Vec3.newTemp(x, y, z);
        float yCos = Mth.cos(-yRot * (float) (Math.PI / 180.0) - (float) Math.PI);
        float ySin = Mth.sin(-yRot * (float) (Math.PI / 180.0) - (float) Math.PI);
        float xCos = -Mth.cos(-xRot * (float) (Math.PI / 180.0));
        float xSin = Mth.sin(-xRot * (float) (Math.PI / 180.0));
        float xa = ySin * xCos;
        float ya = xSin;
        float za = yCos * xCos;
        double range = 5.0;
        Vec3 p = from.add(xa * range, ya * range, za * range);
        HitResult h = level.clip(from, p, this.content == 0);
        if (h == null) {
            return instance;
        }

        if (h.type == HitResult.Type.TILE) {
            int xt = h.x;
            int yt = h.y;
            int zt = h.z;
            if (!level.mayInteract(player, xt, yt, zt)) {
                return instance;
            }

            if (this.content == 0) {
                if (level.getMaterial(xt, yt, zt) == Material.water && level.getData(xt, yt, zt) == 0) {
                    level.setTile(xt, yt, zt, 0);
                    return new ItemInstance(Item.bucket_water);
                }

                if (level.getMaterial(xt, yt, zt) == Material.lava && level.getData(xt, yt, zt) == 0) {
                    level.setTile(xt, yt, zt, 0);
                    return new ItemInstance(Item.bucket_lava);
                }
            } else {
                if (this.content < 0) {
                    return new ItemInstance(Item.bucket_empty);
                }

                if (h.f == 0) {
                    yt--;
                }

                if (h.f == 1) {
                    yt++;
                }

                if (h.f == 2) {
                    zt--;
                }

                if (h.f == 3) {
                    zt++;
                }

                if (h.f == 4) {
                    xt--;
                }

                if (h.f == 5) {
                    xt++;
                }

                if (level.isEmptyTile(xt, yt, zt) || !level.getMaterial(xt, yt, zt).isSolid()) {
                    if (level.dimension.ultraWarm && this.content == Tile.water.id) {
                        level.playSound(x + 0.5, y + 0.5, z + 0.5, "random.fizz", 0.5F, 2.6F + (level.random.nextFloat() - level.random.nextFloat()) * 0.8F);

                        for (int i = 0; i < 8; i++) {
                            level.addParticle("largesmoke", xt + Math.random(), yt + Math.random(), zt + Math.random(), 0.0, 0.0, 0.0);
                        }
                    } else {
                        level.setTileAndData(xt, yt, zt, this.content, 0);
                    }

                    return new ItemInstance(Item.bucket_empty);
                }
            }
        } else if (this.content == 0 && h.entity instanceof Cow) {
            return new ItemInstance(Item.milk);
        }

        return instance;
    }
}
