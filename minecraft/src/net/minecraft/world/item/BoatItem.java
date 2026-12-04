package net.minecraft.world.item;

import net.minecraft.world.entity.item.Boat;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.phys.HitResult;
import net.minecraft.world.phys.Vec3;
import util.Mth;

public class BoatItem extends Item {
    public BoatItem(int id) {
        super(id);
        this.maxStackSize = 1;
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
        HitResult h = level.clip(from, p, true);
        if (h == null) {
            return instance;
        }

        if (h.type == HitResult.Type.TILE) {
            int xt = h.x;
            int yt = h.y;
            int zt = h.z;
            if (!level.isOnline) {
                if (level.getTile(xt, yt, zt) == Tile.topSnow.id) {
                    yt--;
                }

                level.addEntity(new Boat(level, xt + 0.5F, yt + 1.0F, zt + 0.5F));
            }

            instance.count--;
        }

        return instance;
    }
}
