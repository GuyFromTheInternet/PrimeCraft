package net.minecraft.client.renderer.tileentity;

import net.minecraft.client.gui.Font;
import net.minecraft.client.model.SignModel;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.level.tile.entity.SignTileEntity;

public class SignRenderer extends TileEntityRenderer<SignTileEntity> {
    private SignModel signModel = new SignModel();

    public void render(SignTileEntity sign, double x, double y, double z, float a) {
        Tile tile = sign.getTile();
        RenderSystem.pushMatrix();
        float size = 0.6666667F;
        if (tile == Tile.sign) {
            RenderSystem.translate((float)x + 0.5F, (float)y + 0.75F * size, (float)z + 0.5F);
            float rot = sign.getData() * 360 / 16.0F;
            RenderSystem.rotate(-rot, 0.0F, 1.0F, 0.0F);
            this.signModel.cube2.visible = true;
        } else {
            int face = sign.getData();
            float rot = 0.0F;
            if (face == 2) {
                rot = 180.0F;
            }

            if (face == 4) {
                rot = 90.0F;
            }

            if (face == 5) {
                rot = -90.0F;
            }

            RenderSystem.translate((float)x + 0.5F, (float)y + 0.75F * size, (float)z + 0.5F);
            RenderSystem.rotate(-rot, 0.0F, 1.0F, 0.0F);
            RenderSystem.translate(0.0F, -0.3125F, -0.4375F);
            this.signModel.cube2.visible = false;
        }

        this.bindTexture("/item/sign.png");
        RenderSystem.pushMatrix();
        RenderSystem.scale(size, -size, -size);
        this.signModel.render();
        RenderSystem.popMatrix();
        Font font = this.getFont();
        float s = 0.016666668F * size;
        RenderSystem.translate(0.0F, 0.5F * size, 0.07F * size);
        RenderSystem.scale(s, -s, s);
        RenderSystem.normal(0.0F, 0.0F, -1.0F * s);
        RenderSystem.depthMask(false);
        byte col = 0;

        for (int i = 0; i < sign.messages.length; i++) {
            String msg = sign.messages[i];
            if (i == sign.selectedLine) {
                msg = "> " + msg + " <";
                font.draw(msg, -font.width(msg) / 2, i * 10 - sign.messages.length * 5, col);
            } else {
                font.draw(msg, -font.width(msg) / 2, i * 10 - sign.messages.length * 5, col);
            }
        }

        RenderSystem.depthMask(true);
        RenderSystem.color(1.0F, 1.0F, 1.0F, 1.0F);
        RenderSystem.popMatrix();
    }
}
