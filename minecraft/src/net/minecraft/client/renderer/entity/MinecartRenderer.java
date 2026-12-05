package net.minecraft.client.renderer.entity;

import net.minecraft.client.model.MinecartModel;
import net.minecraft.client.model.Model;
import net.minecraft.client.renderer.TileRenderer;
import net.minecraft.client.renderer.WorldLight;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.world.entity.item.Minecart;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.phys.Vec3;
import util.Mth;

public class MinecartRenderer extends EntityRenderer<Minecart> {
    protected Model model;

    public MinecartRenderer() {
        this.model = new MinecartModel();
    }

    public void render(Minecart cart, double x, double y, double z, float rot, float a) {
        RenderSystem.pushMatrix();
        double xx = cart.xOld + (cart.x - cart.xOld) * a;
        double yy = cart.yOld + (cart.y - cart.yOld) * a;
        double zz = cart.zOld + (cart.z - cart.zOld) * a;
        double r = 0.3F;
        Vec3 p = cart.getPos(xx, yy, zz);
        float xRot = cart.xRotO + (cart.xRot - cart.xRotO) * a;
        if (p != null) {
            Vec3 p0 = cart.getPosOffs(xx, yy, zz, r);
            Vec3 p1 = cart.getPosOffs(xx, yy, zz, -r);
            if (p0 == null) {
                p0 = p;
            }

            if (p1 == null) {
                p1 = p;
            }

            x += p.x - xx;
            y += (p0.y + p1.y) / 2.0 - yy;
            z += p.z - zz;
            Vec3 dir = p1.add(-p0.x, -p0.y, -p0.z);
            if (dir.length() != 0.0) {
                dir = dir.normalize();
                rot = (float)(Math.atan2(dir.z, dir.x) * 180.0 / Math.PI);
                xRot = (float)(Math.atan(dir.y) * 73.0);
            }
        }

        RenderSystem.translate((float)x, (float)y, (float)z);
        RenderSystem.rotate(180.0F - rot, 0.0F, 1.0F, 0.0F);
        RenderSystem.rotate(-xRot, 0.0F, 0.0F, 1.0F);
        float hurt = cart.hurtTime - a;
        float dmg = cart.damage - a;
        if (dmg < 0.0F) {
            dmg = 0.0F;
        }

        if (hurt > 0.0F) {
            RenderSystem.rotate(Mth.sin(hurt) * hurt * dmg / 10.0F * cart.hurtDir, 1.0F, 0.0F, 0.0F);
        }

        if (cart.type != 0) {
            this.bindBlockAtlas();
            float ss = 0.75F;
            RenderSystem.scale(ss, ss, ss);
            RenderSystem.translate(0.0F, 0.3125F, 0.0F);
            RenderSystem.rotate(90.0F, 0.0F, 1.0F, 0.0F);
            WorldLight.forEntity(cart, a);
            if (cart.type == 1) {
                new TileRenderer().renderTile(Tile.chest, 0);
            } else if (cart.type == 2) {
                new TileRenderer().renderTile(Tile.furnace, 0);
            }

            RenderSystem.rotate(-90.0F, 0.0F, 1.0F, 0.0F);
            RenderSystem.translate(0.0F, -0.3125F, 0.0F);
            RenderSystem.scale(1.0F / ss, 1.0F / ss, 1.0F / ss);
        }

        this.bindTexture("/item/cart.png");
        RenderSystem.scale(-1.0F, -1.0F, 1.0F);
        this.model.render(0.0F, 0.0F, -0.1F, 0.0F, 0.0F, 0.0625F);
        RenderSystem.popMatrix();
    }
}
