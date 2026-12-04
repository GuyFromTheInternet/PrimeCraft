package net.minecraft.client.renderer;

import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import net.minecraft.client.renderer.culling.Culler;
import net.minecraft.client.renderer.entity.ItemRenderer;
import net.minecraft.client.renderer.tileentity.TileEntityRenderDispatcher;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.Region;
import net.minecraft.world.level.chunk.LevelChunk;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.level.tile.entity.TileEntity;
import net.minecraft.world.phys.AABB;
import org.lwjgl.opengl.GL11;
import util.Mth;

public class Chunk {
    public Level level;
    private int lists = -1;
    private static Tesselator t = Tesselator.instance;
    public static int updates = 0;
    public int x;
    public int y;
    public int z;
    public int xs;
    public int ys;
    public int zs;
    public int xRender;
    public int yRender;
    public int zRender;
    public int xRenderOffs;
    public int yRenderOffs;
    public int zRenderOffs;
    public boolean visible = false;
    public boolean[] empty = new boolean[2];
    public int xm;
    public int ym;
    public int zm;
    public float radius;
    public boolean dirty;
    public AABB bb;
    public int id;
    public boolean occlusion_visible = true;
    public boolean occlusion_querying;
    public int occlusion_id;
    public boolean skyLit;
    private boolean compiled = false;
    public List<TileEntity> renderableTileEntities = new ArrayList<>();
    private List<TileEntity> globalRenderableTileEntities;

    public Chunk(Level level, List<TileEntity> globalRenderableTileEntities, int x, int y, int z, int size, int lists) {
        this.level = level;
        this.globalRenderableTileEntities = globalRenderableTileEntities;
        this.xs = this.ys = this.zs = size;
        this.radius = Mth.sqrt(this.xs * this.xs + this.ys * this.ys + this.zs * this.zs) / 2.0F;
        this.lists = lists;
        this.x = -999;
        this.setPos(x, y, z);
        this.dirty = false;
    }

    public void setPos(int x, int y, int z) {
        if (x != this.x || y != this.y || z != this.z) {
            this.reset();
            this.x = x;
            this.y = y;
            this.z = z;
            this.xm = x + this.xs / 2;
            this.ym = y + this.ys / 2;
            this.zm = z + this.zs / 2;
            this.xRenderOffs = x & 1023;
            this.yRenderOffs = y;
            this.zRenderOffs = z & 1023;
            this.xRender = x - this.xRenderOffs;
            this.yRender = y - this.yRenderOffs;
            this.zRender = z - this.zRenderOffs;
            float g = 6.0F;
            this.bb = AABB.newPermanent(x - g, y - g, z - g, x + this.xs + g, y + this.ys + g, z + this.zs + g);
            GL11.glNewList(this.lists + 2, 4864);
            ItemRenderer.renderFlat(
                AABB.newTemp(
                    this.xRenderOffs - g,
                    this.yRenderOffs - g,
                    this.zRenderOffs - g,
                    this.xRenderOffs + this.xs + g,
                    this.yRenderOffs + this.ys + g,
                    this.zRenderOffs + this.zs + g
                )
            );
            GL11.glEndList();
            this.setDirty();
        }
    }

    private void translateToPos() {
        GL11.glTranslatef(this.xRenderOffs, this.yRenderOffs, this.zRenderOffs);
    }

    public void rebuild() {
        if (this.dirty) {
            updates++;
            int x0 = this.x;
            int y0 = this.y;
            int z0 = this.z;
            int x1 = this.x + this.xs;
            int y1 = this.y + this.ys;
            int z1 = this.z + this.zs;

            for (int l = 0; l < 2; l++) {
                this.empty[l] = true;
            }

            LevelChunk.touchedSky = false;
            HashSet hashSet = new HashSet();
            hashSet.addAll(this.renderableTileEntities);
            this.renderableTileEntities.clear();
            byte r = 1;
            Region region = new Region(this.level, x0 - r, y0 - r, z0 - r, x1 + r, y1 + r, z1 + r);
            TileRenderer tileRenderer = new TileRenderer(region);

            for (int l = 0; l < 2; l++) {
                boolean renderNextLayer = false;
                boolean rendered = false;
                boolean started = false;

                for (int y = y0; y < y1; y++) {
                    for (int z = z0; z < z1; z++) {
                        for (int x = x0; x < x1; x++) {
                            int tileId = region.getTile(x, y, z);
                            if (tileId > 0) {
                                if (!started) {
                                    started = true;
                                    GL11.glNewList(this.lists + l, 4864);
                                    GL11.glPushMatrix();
                                    this.translateToPos();
                                    float ss = 1.000001F;
                                    GL11.glTranslatef(-this.zs / 2.0F, -this.ys / 2.0F, -this.zs / 2.0F);
                                    GL11.glScalef(ss, ss, ss);
                                    GL11.glTranslatef(this.zs / 2.0F, this.ys / 2.0F, this.zs / 2.0F);
                                    t.begin();
                                    t.offset(-this.x, -this.y, -this.z);
                                }

                                if (l == 0 && Tile.isEntityTile[tileId]) {
                                    TileEntity et = region.getTileEntity(x, y, z);
                                    if (TileEntityRenderDispatcher.instance.hasRenderer(et)) {
                                        this.renderableTileEntities.add(et);
                                    }
                                }

                                Tile tile = Tile.tiles[tileId];
                                int renderLayer = tile.getRenderLayer();
                                if (renderLayer != l) {
                                    renderNextLayer = true;
                                } else if (renderLayer == l) {
                                    rendered |= tileRenderer.tesselateInWorld(tile, x, y, z);
                                }
                            }
                        }
                    }
                }

                if (started) {
                    t.end();
                    GL11.glPopMatrix();
                    GL11.glEndList();
                    t.offset(0.0, 0.0, 0.0);
                } else {
                    rendered = false;
                }

                if (rendered) {
                    this.empty[l] = false;
                }

                if (!renderNextLayer) {
                    break;
                }
            }

            HashSet hashSet2 = new HashSet();
            hashSet2.addAll(this.renderableTileEntities);
            hashSet2.removeAll(hashSet);
            this.globalRenderableTileEntities.addAll(hashSet2);
            hashSet.removeAll(this.renderableTileEntities);
            this.globalRenderableTileEntities.removeAll(hashSet);
            this.skyLit = LevelChunk.touchedSky;
            this.compiled = true;
        }
    }

    public float distanceToSqr(Entity player) {
        float xd = (float)(player.x - this.xm);
        float yd = (float)(player.y - this.ym);
        float zd = (float)(player.z - this.zm);
        return xd * xd + yd * yd + zd * zd;
    }

    public void reset() {
        for (int i = 0; i < 2; i++) {
            this.empty[i] = true;
        }

        this.visible = false;
        this.compiled = false;
    }

    public void delete() {
        this.reset();
        this.level = null;
    }

    public int getList(int layer) {
        if (!this.visible) {
            return -1;
        } else {
            return !this.empty[layer] ? this.lists + layer : -1;
        }
    }

    public void cull(Culler culler) {
        this.visible = culler.isVisible(this.bb);
    }

    public void renderBB() {
        GL11.glCallList(this.lists + 2);
    }

    public boolean isEmpty() {
        return !this.compiled ? false : this.empty[0] && this.empty[1];
    }

    public void setDirty() {
        this.dirty = true;
    }
}
