package net.minecraft.client.renderer.tileentity;

import java.util.HashMap;
import java.util.Map;
import net.minecraft.client.renderer.entity.EntityRenderDispatcher;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.EntityIO;
import net.minecraft.world.level.tile.entity.MobSpawnerTileEntity;

public class MobSpawnerRenderer extends TileEntityRenderer<MobSpawnerTileEntity> {
    private Map<String, Entity> models = new HashMap<>();

    public void render(MobSpawnerTileEntity spawner, double x, double y, double z, float a) {
        RenderSystem.pushMatrix();
        RenderSystem.translate((float)x + 0.5F, (float)y, (float)z + 0.5F);
        Entity e = this.models.get(spawner.getEntityId());
        if (e == null) {
            e = EntityIO.newEntity(spawner.getEntityId(), null);
            this.models.put(spawner.getEntityId(), e);
        }

        if (e != null) {
            e.setLevel(spawner.level);
            float s = 0.4375F;
            RenderSystem.translate(0.0F, 0.4F, 0.0F);
            RenderSystem.rotate((float)(spawner.oSpin + (spawner.spin - spawner.oSpin) * a) * 10.0F, 0.0F, 1.0F, 0.0F);
            RenderSystem.rotate(-30.0F, 1.0F, 0.0F, 0.0F);
            RenderSystem.translate(0.0F, -0.4F, 0.0F);
            RenderSystem.scale(s, s, s);
            e.moveTo(x, y, z, 0.0F, 0.0F);
            EntityRenderDispatcher.instance.render(e, 0.0, 0.0, 0.0, 0.0F, a);
            // The model is kept for every spawner of its kind, here and in later worlds: holding this world in the
            // meantime would keep it, every chunk of it, after the game had left it for another.
            e.setLevel(null);
        }

        RenderSystem.popMatrix();
    }
}
