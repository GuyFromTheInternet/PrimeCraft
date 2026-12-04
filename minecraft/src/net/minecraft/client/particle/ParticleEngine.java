package net.minecraft.client.particle;

import java.util.ArrayList;
import java.util.List;
import java.util.Random;
import net.minecraft.client.renderer.Tesselator;
import net.minecraft.client.renderer.Textures;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.Tile;
import org.lwjgl.opengl.GL11;
import util.Mth;

public class ParticleEngine {
    protected Level level;
    private List<Particle>[] particles = new List[4];
    private Textures textures;
    private Random random = new Random();

    public ParticleEngine(Level level, Textures textures) {
        if (level != null) {
            this.level = level;
        }

        this.textures = textures;

        for (int i = 0; i < 4; i++) {
            this.particles[i] = new ArrayList<>();
        }
    }

    public void add(Particle p) {
        int t = p.getParticleTexture();
        if (this.particles[t].size() >= 4000) {
            this.particles[t].remove(0);
        }

        this.particles[t].add(p);
    }

    public void tick() {
        for (int tt = 0; tt < 4; tt++) {
            for (int i = 0; i < this.particles[tt].size(); i++) {
                Particle p = this.particles[tt].get(i);
                p.tick();
                if (p.removed) {
                    this.particles[tt].remove(i--);
                }
            }
        }
    }

    public void render(Entity player, float a) {
        float xa = Mth.cos(player.yRot * (float) Math.PI / 180.0F);
        float za = Mth.sin(player.yRot * (float) Math.PI / 180.0F);
        float xa2 = -za * Mth.sin(player.xRot * (float) Math.PI / 180.0F);
        float za2 = xa * Mth.sin(player.xRot * (float) Math.PI / 180.0F);
        float ya = Mth.cos(player.xRot * (float) Math.PI / 180.0F);
        Particle.xOff = player.xOld + (player.x - player.xOld) * a;
        Particle.yOff = player.yOld + (player.y - player.yOld) * a;
        Particle.zOff = player.zOld + (player.z - player.zOld) * a;

        for (int tt = 0; tt < 3; tt++) {
            if (this.particles[tt].size() != 0) {
                if (tt == 0) {
                    this.textures.bindParticleAtlas();
                }

                if (tt == 1) {
                    this.textures.bindBlockAtlas();
                }

                if (tt == 2) {
                    this.textures.bindItemAtlas();
                }

                Tesselator t = Tesselator.instance;
                t.begin();

                for (int i = 0; i < this.particles[tt].size(); i++) {
                    Particle p = this.particles[tt].get(i);
                    p.render(t, a, xa, ya, za, xa2, za2);
                }

                t.end();
            }
        }
    }

    public void renderLit(Entity player, float a) {
        byte tt = 3;
        if (this.particles[tt].size() != 0) {
            Tesselator t = Tesselator.instance;

            for (int i = 0; i < this.particles[tt].size(); i++) {
                Particle p = this.particles[tt].get(i);
                p.render(t, a, 0.0F, 0.0F, 0.0F, 0.0F, 0.0F);
            }
        }
    }

    public void setLevel(Level level) {
        this.level = level;

        for (int tt = 0; tt < 4; tt++) {
            this.particles[tt].clear();
        }
    }

    public void destroy(int x, int y, int z, int tid, int data) {
        if (tid != 0) {
            Tile tile = Tile.tiles[tid];
            byte SD = 4;

            for (int xx = 0; xx < SD; xx++) {
                for (int yy = 0; yy < SD; yy++) {
                    for (int zz = 0; zz < SD; zz++) {
                        double xp = x + (xx + 0.5) / SD;
                        double yp = y + (yy + 0.5) / SD;
                        double zp = z + (zz + 0.5) / SD;
                        int face = this.random.nextInt(6);
                        this.add(new TerrainParticle(this.level, xp, yp, zp, xp - x - 0.5, yp - y - 0.5, zp - z - 0.5, tile, face, data).init(x, y, z));
                    }
                }
            }
        }
    }

    public void crack(int x, int y, int z, int face) {
        int tid = this.level.getTile(x, y, z);
        if (tid != 0) {
            Tile tile = Tile.tiles[tid];
            float r = 0.1F;
            double xp = x + this.random.nextDouble() * (tile.xx1 - tile.xx0 - r * 2.0F) + r + tile.xx0;
            double yp = y + this.random.nextDouble() * (tile.yy1 - tile.yy0 - r * 2.0F) + r + tile.yy0;
            double zp = z + this.random.nextDouble() * (tile.zz1 - tile.zz0 - r * 2.0F) + r + tile.zz0;
            if (face == 0) {
                yp = y + tile.yy0 - r;
            }

            if (face == 1) {
                yp = y + tile.yy1 + r;
            }

            if (face == 2) {
                zp = z + tile.zz0 - r;
            }

            if (face == 3) {
                zp = z + tile.zz1 + r;
            }

            if (face == 4) {
                xp = x + tile.xx0 - r;
            }

            if (face == 5) {
                xp = x + tile.xx1 + r;
            }

            this.add(
                new TerrainParticle(this.level, xp, yp, zp, 0.0, 0.0, 0.0, tile, face, this.level.getData(x, y, z)).init(x, y, z).setPower(0.2F).scale(0.6F)
            );
        }
    }

    public String countParticles() {
        return "" + (this.particles[0].size() + this.particles[1].size() + this.particles[2].size());
    }
}
