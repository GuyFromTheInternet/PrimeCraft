package net.minecraft.client.renderer.tileentity;

import net.minecraft.client.Lighting;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.Tesselator;
import net.minecraft.client.renderer.TileRenderer;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.PistonBaseTile;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.level.tile.entity.PistonPieceEntity;
import org.lwjgl.opengl.GL11;

public class PistonPieceRenderer extends TileEntityRenderer<PistonPieceEntity> {
    private TileRenderer tileRenderer;

    public void render(PistonPieceEntity pistonPieceEntity, double x, double y, double z, float a) {
        Tile tile = Tile.tiles[pistonPieceEntity.getBlockId()];
        if (tile != null && pistonPieceEntity.getProgress(a) < 1.0F) {
            Tesselator t = Tesselator.instance;
            this.bindBlockAtlas();
            Lighting.turnOff();
            GL11.glBlendFunc(770, 771);
            GL11.glEnable(3042);
            GL11.glDisable(2884);
            if (Minecraft.useAmbientOcclusion()) {
                GL11.glShadeModel(7425);
            } else {
                GL11.glShadeModel(7424);
            }

            t.begin();
            t.offset(
                (float)x - pistonPieceEntity.x + pistonPieceEntity.getXOffset(a),
                (float)y - pistonPieceEntity.y + pistonPieceEntity.getYOffset(a),
                (float)z - pistonPieceEntity.z + pistonPieceEntity.getZOffset(a)
            );
            t.color(1, 1, 1);
            if (tile == Tile.pistonArm && pistonPieceEntity.getProgress(a) < 0.5F) {
                this.tileRenderer.tesselatePistonArmInWorldNoCulling(tile, pistonPieceEntity.x, pistonPieceEntity.y, pistonPieceEntity.z, false);
            } else if (pistonPieceEntity.isBase() && !pistonPieceEntity.isExtending()) {
                Tile.pistonArm.setHeadTexture(((PistonBaseTile)tile).getHeadTexture());
                this.tileRenderer
                    .tesselatePistonArmInWorldNoCulling(
                        Tile.pistonArm, pistonPieceEntity.x, pistonPieceEntity.y, pistonPieceEntity.z, pistonPieceEntity.getProgress(a) < 0.5F
                    );
                Tile.pistonArm.clearHeadTexture();
                t.offset((float)x - pistonPieceEntity.x, (float)y - pistonPieceEntity.y, (float)z - pistonPieceEntity.z);
                this.tileRenderer.tesselatePistonBaseInWorldNoCulling(tile, pistonPieceEntity.x, pistonPieceEntity.y, pistonPieceEntity.z);
            } else {
                this.tileRenderer.tesselateInWorldNoCulling(tile, pistonPieceEntity.x, pistonPieceEntity.y, pistonPieceEntity.z);
            }

            t.offset(0.0, 0.0, 0.0);
            t.end();
            Lighting.turnOn();
        }
    }

    public void onNewLevel(Level level) {
        this.tileRenderer = new TileRenderer(level);
    }
}
