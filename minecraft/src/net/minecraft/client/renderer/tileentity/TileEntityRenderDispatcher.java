package net.minecraft.client.renderer.tileentity;

import java.util.HashMap;
import java.util.Map;
import net.minecraft.client.gui.Font;
import net.minecraft.client.renderer.Textures;
import net.minecraft.client.renderer.WorldLight;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.entity.MobSpawnerTileEntity;
import net.minecraft.world.level.tile.entity.PistonPieceEntity;
import net.minecraft.world.level.tile.entity.SignTileEntity;
import net.minecraft.world.level.tile.entity.TileEntity;

public class TileEntityRenderDispatcher {
    private Map<Class<? extends TileEntity>, TileEntityRenderer<? extends TileEntity>> renderers = new HashMap<>();
    public static TileEntityRenderDispatcher instance = new TileEntityRenderDispatcher();
    private Font font;
    public static double xOff;
    public static double yOff;
    public static double zOff;
    public Textures textures;
    public Level level;
    public Mob player;
    public float playerRotY;
    public float playerRotX;
    public double xPlayer;
    public double yPlayer;
    public double zPlayer;

    private TileEntityRenderDispatcher() {
        this.renderers.put(SignTileEntity.class, new SignRenderer());
        this.renderers.put(MobSpawnerTileEntity.class, new MobSpawnerRenderer());
        this.renderers.put(PistonPieceEntity.class, new PistonPieceRenderer());

        for (TileEntityRenderer renderer : this.renderers.values()) {
            renderer.init(this);
        }
    }

    public <T extends TileEntity> TileEntityRenderer<T> getRenderer(Class<? extends TileEntity> e) {
        TileEntityRenderer r = this.renderers.get(e);
        if (r == null && e != TileEntity.class) {
            r = this.getRenderer((Class<? extends TileEntity>)e.getSuperclass());
            this.renderers.put(e, r);
        }

        return r;
    }

    public boolean hasRenderer(TileEntity e) {
        return this.getRenderer(e) != null;
    }

    public <T extends TileEntity> TileEntityRenderer<T> getRenderer(TileEntity e) {
        return e == null ? null : this.getRenderer((Class<? extends TileEntity>)e.getClass());
    }

    public void prepare(Level level, Textures textures, Font font, Mob player, float a) {
        if (this.level != level) {
            this.setLevel(level);
        }

        this.textures = textures;
        this.player = player;
        this.font = font;
        this.playerRotY = player.yRotO + (player.yRot - player.yRotO) * a;
        this.playerRotX = player.xRotO + (player.xRot - player.xRotO) * a;
        this.xPlayer = player.xOld + (player.x - player.xOld) * a;
        this.yPlayer = player.yOld + (player.y - player.yOld) * a;
        this.zPlayer = player.zOld + (player.z - player.zOld) * a;
    }

    public void render(TileEntity e, float a) {
        if (e.distanceToSqr(this.xPlayer, this.yPlayer, this.zPlayer) < 4096.0) {
            int light = this.level.getLightColor(e.x, e.y, e.z, 0);
            WorldLight.setLight(light);
            RenderSystem.color(1.0F, 1.0F, 1.0F);
            this.render(e, e.x - xOff, e.y - yOff, e.z - zOff, a);
        }
    }

    public void render(TileEntity entity, double x, double y, double z, float a) {
        TileEntityRenderer renderer = this.getRenderer(entity);
        if (renderer != null) {
            renderer.render(entity, x, y, z, a);
        }
    }

    public void setLevel(Level level) {
        this.level = level;

        for (TileEntityRenderer cit : this.renderers.values()) {
            if (cit != null) {
                cit.onNewLevel(level);
            }
        }
    }

    public Font getFont() {
        return this.font;
    }
}
