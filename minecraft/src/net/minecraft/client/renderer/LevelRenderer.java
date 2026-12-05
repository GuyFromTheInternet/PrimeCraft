package net.minecraft.client.renderer;

import java.util.ArrayList;
import java.util.List;
import java.util.Random;
import net.minecraft.client.Lighting;
import net.minecraft.client.Minecraft;
import net.minecraft.client.particle.BreakingItemParticle;
import net.minecraft.client.particle.BubbleParticle;
import net.minecraft.client.particle.ExplodeParticle;
import net.minecraft.client.particle.FallingLeafParticle;
import net.minecraft.client.particle.FlameParticle;
import net.minecraft.client.particle.FootstepParticle;
import net.minecraft.client.particle.HeartParticle;
import net.minecraft.client.particle.LavaParticle;
import net.minecraft.client.particle.NoteParticle;
import net.minecraft.client.particle.PortalParticle;
import net.minecraft.client.particle.RedDustParticle;
import net.minecraft.client.particle.SmokeParticle;
import net.minecraft.client.particle.SnowShovelParticle;
import net.minecraft.client.particle.SplashParticle;
import net.minecraft.client.renderer.culling.Culler;
import net.minecraft.client.renderer.entity.EntityRenderDispatcher;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.client.renderer.terrain.TerrainRenderer;
import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.client.renderer.tileentity.TileEntityRenderDispatcher;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.item.FallingTile;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.entity.projectile.Fireball;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.item.RecordingItem;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelListener;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.level.tile.entity.TileEntity;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.HitResult;
import net.minecraft.world.phys.Vec3;
import util.Mth;

public class LevelRenderer implements LevelListener {
    public List<TileEntity> renderableTileEntities = new ArrayList<>();
    private Level level;
    private Textures textures;
    /** The world's blocks: built into meshes on threads of their own, and drawn many sections to a call. */
    private final TerrainRenderer terrain;
    private Minecraft mc;
    private TileRenderer tileRenderer;
    private int ticks = 0;
    private final SkyRenderer skyRenderer;
    private final CloudRenderer cloudRenderer;
    /** The sun's shade and the moving lights, round the camera. */
    public final LightVolume lightVolume;
    public final SunShadow sunShadow;
    private int lastViewDistance = -1;
    private int noEntityRenderFrames = 2;
    private int totalEntities;
    private int renderedEntities;
    private int culledEntities;
    int frame = 0;
    public float destroyProgress;
    /** The cracks drawn over a block being broken, from barely started to almost broken. */
    private final Icon[] destroyStages = new Icon[10];

    public LevelRenderer(Minecraft mc, Textures textures) {
        this.mc = mc;
        this.textures = textures;
        this.skyRenderer = new SkyRenderer(mc, textures);
        this.cloudRenderer = new CloudRenderer(mc, textures);
        this.lightVolume = new LightVolume();
        EntityRenderDispatcher.instance.lightVolume = this.lightVolume;
        this.sunShadow = new SunShadow();
        this.terrain = new TerrainRenderer(this.renderableTileEntities);
        textures.getBlockAtlas().addRegistrar(register -> {
            for (int stage = 0; stage < this.destroyStages.length; stage++) {
                this.destroyStages[stage] = register.registerIcon("destroy_stage_" + stage);
            }
        });
        // Chunk meshes hold texture coordinates, which move when the block atlas is rebuilt.
        textures.getBlockAtlas().addReloadListener(() -> {
            if (this.level != null) {
                this.allChanged();
            }
        });
    }

    public void setLevel(Level level) {
        if (this.level != null) {
            this.level.removeListener(this);
        }

        EntityRenderDispatcher.instance.setLevel(level);
        this.level = level;
        this.terrain.setLevel(level);
        this.lightVolume.setLevel(level);
        this.tileRenderer = new TileRenderer(level);
        if (level != null) {
            level.addListener(this);
            this.allChanged();
        }
    }

    /** Starts the clouds' drift over from where a newly started game has them; the test harness does this for each new world. */
    public void resetCloudDrift() {
        this.ticks = 0;
        this.mc.gameRenderer.atmosphere.resetCloudDrift();
    }

    /**
     * How far the terrain surely reaches from the camera in every direction, in blocks: half the width of the grid of
     * sections kept round it, less 8 blocks because the grid moves a whole section at a time, and 4 more that the camera
     * can go before the grid follows it. Further out there may be nothing, so the fog must have closed by then.
     */
    public float getTerrainReach() {
        return this.terrain.getTerrainReach();
    }

    /** Builds every section again, in a grid for the view distance: when the view distance, graphics or textures change. */
    public void allChanged() {
        Tile.leaves.setFancy(this.mc.options.fancyGraphics);
        this.lastViewDistance = this.mc.options.viewDistance;
        this.terrain.allChanged(this.lastViewDistance, this.level != null ? this.mc.cameraTargetPlayer : null);
        this.noEntityRenderFrames = 2;
    }

    public void renderEntities(Vec3 cam, Culler culler, float a) {
        // The dispatchers learn this frame's camera even in the first frames after the world loads, which draw no
        // entities: a screen opened at once (the inventory) still draws the player with them.
        TileEntityRenderDispatcher.instance.prepare(this.level, this.textures, this.mc.font, this.mc.cameraTargetPlayer, a);
        EntityRenderDispatcher.instance.prepare(this.level, this.textures, this.mc.font, this.mc.cameraTargetPlayer, this.mc.options, a);
        if (this.noEntityRenderFrames > 0) {
            this.noEntityRenderFrames--;
        } else {
            this.totalEntities = 0;
            this.renderedEntities = 0;
            this.culledEntities = 0;
            Mob player = this.mc.cameraTargetPlayer;
            EntityRenderDispatcher.xOff = player.xOld + (player.x - player.xOld) * a;
            EntityRenderDispatcher.yOff = player.yOld + (player.y - player.yOld) * a;
            EntityRenderDispatcher.zOff = player.zOld + (player.z - player.zOld) * a;
            TileEntityRenderDispatcher.xOff = player.xOld + (player.x - player.xOld) * a;
            TileEntityRenderDispatcher.yOff = player.yOld + (player.y - player.yOld) * a;
            TileEntityRenderDispatcher.zOff = player.zOld + (player.z - player.zOld) * a;
            List entities = this.level.getAllEntities();
            this.totalEntities = entities.size();

            for (int i = 0; i < this.level.levelEntities.size(); i++) {
                Entity e = this.level.levelEntities.get(i);
                this.renderedEntities++;
                if (e.shouldRender(cam)) {
                    EntityRenderDispatcher.instance.render(e, a);
                }
            }

            for (int i = 0; i < entities.size(); i++) {
                Entity entity = (Entity)entities.get(i);
                if (entity.shouldRender(cam)
                    && (entity.alwaysVisible || culler.isVisible(entity.bb))
                    && (entity != this.mc.cameraTargetPlayer || this.mc.options.thirdPersonView || this.mc.cameraTargetPlayer.isSleeping())) {
                    int y = Mth.floor(entity.y);
                    if (y < 0) {
                        y = 0;
                    }

                    if (y >= 128) {
                        y = 127;
                    }

                    if (this.level.hasChunkAt(Mth.floor(entity.x), y, Mth.floor(entity.z))) {
                        this.renderedEntities++;
                        EntityRenderDispatcher.instance.render(entity, a);
                    }
                }
            }

            for (int i = 0; i < this.renderableTileEntities.size(); i++) {
                TileEntityRenderDispatcher.instance.render(this.renderableTileEntities.get(i), a);
            }
        }
    }

    /**
     * Draws what casts the sun's shadows into its shadow map (see {@link SunShadow}), for the camera at x, y, z: the
     * solid blocks of every chunk in the light's box, wherever the camera looks, then the entities and block entities
     * in it within reach of the camera. The camera's own player only when it is drawn too (from behind, or asleep): seen
     * from its own eyes its body turns after the view and its arms sway, and the shadow of that would stir all round
     * the player and over the hand in front of the eyes.
     */
    /** The terrain's renderer, for tests that look inside it. */
    public net.minecraft.client.renderer.terrain.TerrainRenderer terrain() {
        return this.terrain;
    }

    public int renderShadowCasters(Culler culler, double x, double y, double z, float reach, float a) {
        if (!this.terrain.hasGrid() || this.level == null) {
            return 0;
        }

        this.textures.bindBlockAtlas();
        RenderSystem.setTerrain(true);
        int drawn = this.terrain.renderShadow(culler, x, y, z);
        RenderSystem.setTerrain(false);

        if (this.noEntityRenderFrames > 0) {
            return drawn;
        }

        Mob camera = this.mc.cameraTargetPlayer;
        TileEntityRenderDispatcher.instance.prepare(this.level, this.textures, this.mc.font, camera, a);
        EntityRenderDispatcher.instance.prepare(this.level, this.textures, this.mc.font, camera, this.mc.options, a);
        EntityRenderDispatcher.xOff = x;
        EntityRenderDispatcher.yOff = y;
        EntityRenderDispatcher.zOff = z;
        TileEntityRenderDispatcher.xOff = x;
        TileEntityRenderDispatcher.yOff = y;
        TileEntityRenderDispatcher.zOff = z;
        double reachSqr = (double)reach * reach;
        List entities = this.level.getAllEntities();
        for (int i = 0; i < entities.size(); i++) {
            Entity e = (Entity)entities.get(i);
            double dx = e.x - x;
            double dz = e.z - z;
            // A ghast's fireball is a light, not a thing in its way.
            if (dx * dx + dz * dz > reachSqr || e instanceof Fireball || !culler.isVisible(e.bb)) {
                continue;
            }

            if (e == camera && !this.mc.options.thirdPersonView && !camera.isSleeping()) {
                continue;
            }

            int ey = Math.min(Math.max(Mth.floor(e.bb.y0), 0), 127);
            if (this.level.hasChunkAt(Mth.floor(e.x), ey, Mth.floor(e.z))) {
                EntityRenderDispatcher.instance.render(e, a);
            }
        }

        for (int i = 0; i < this.renderableTileEntities.size(); i++) {
            TileEntity te = this.renderableTileEntities.get(i);
            if (culler.isVisible(AABB.newTemp(te.x, te.y, te.z, te.x + 1, te.y + 1, te.z + 1))) {
                TileEntityRenderDispatcher.instance.render(te, a);
            }
        }

        return drawn;
    }

    /** Counts sections waiting to be built or being built; with visibleOnly, only those inside the last culled view. */
    public int countDirtyChunks(boolean visibleOnly) {
        return this.terrain.countDirty(visibleOnly);
    }

    /**
     * Builds the dirty sections inside the last culled view, nearest to the camera first, until none are left or the
     * deadline (System.nanoTime) passes. Returns how many were built.
     */
    public int rebuildVisibleDirtyChunks(final Mob camera, long deadline) {
        return this.rebuildDirtyChunks(camera, deadline, true);
    }

    /**
     * Builds dirty sections on this thread, nearest to the camera first, until none are left or the deadline
     * (System.nanoTime) passes: with visibleOnly, only those inside the last culled view. Returns how many were built.
     */
    public int rebuildDirtyChunks(final Mob camera, long deadline, boolean visibleOnly) {
        return this.terrain.rebuildDirty(camera, deadline, visibleOnly);
    }

    public String gatherStats1() {
        return this.terrain.gatherStats();
    }

    /** What building and keeping the terrain costs, for the debug screen. */
    public String gatherTerrainStats() {
        return this.terrain.gatherBuildStats();
    }

    public String gatherStats2() {
        return "E: "
            + this.renderedEntities
            + "/"
            + this.totalEntities
            + ". B: "
            + this.culledEntities
            + ", I: "
            + (this.totalEntities - this.culledEntities - this.renderedEntities);
    }

    /** Draws a layer of the world's blocks in view (0 solid, 1 water and ice); returns how many sections it drew. */
    public int render(Mob player, int layer, double alpha) {
        if (this.mc.options.viewDistance != this.lastViewDistance) {
            this.allChanged();
        }

        double xCam = player.xOld + (player.x - player.xOld) * alpha;
        double yCam = player.yOld + (player.y - player.yOld) * alpha;
        double zCam = player.zOld + (player.z - player.zOld) * alpha;
        this.terrain.follow(player.x, player.y, player.z);
        Lighting.turnOff();
        RenderSystem.setTerrain(true);
        int count = this.terrain.render(layer, xCam, yCam, zCam);
        RenderSystem.setTerrain(false);
        return count;
    }

    /** Draws the sections the last {@link #render} drew again: fancy water is drawn twice, its depth first. */
    public void renderSameAsLast(int layer, double alpha) {
        RenderSystem.setTerrain(true);
        this.terrain.renderSameAsLast(layer);
        RenderSystem.setTerrain(false);
    }

    public void tick() {
        this.ticks++;
    }

    public void renderSky(float alpha) {
        this.skyRenderer.render(alpha);
    }

    public void renderClouds(float alpha) {
        if (this.mc.harness != null && this.mc.harness.cloudsHidden) {
            return;
        }

        if (!this.mc.level.dimension.foggy) {
            this.cloudRenderer.render(alpha);
        }
    }

    public boolean isCloudAt(double x, double y, double z, float a) {
        return false;
    }

    /**
     * The frame's building: what finished is put on the graphics card, what changed near the player is built at once,
     * and the rest is handed to the builder threads. Always done in one call (the threads do the rest meanwhile).
     */
    public boolean updateDirtyChunks(Mob player, boolean force) {
        this.terrain.update(player.x, player.y, player.z);
        return true;
    }

    public void renderHit(Entity camera, HitResult h, int mode, ItemInstance inventoryItem, float a) {
        Tesselator t = Tesselator.instance;
        RenderSystem.enableBlend();
        RenderSystem.enableAlphaTest();
        RenderSystem.blendFunc(770, 1);
        RenderSystem.color(1.0F, 1.0F, 1.0F, (Mth.sin((float)System.currentTimeMillis() / 100.0F) * 0.2F + 0.4F) * 0.5F);
        if (mode == 0) {
            if (this.destroyProgress > 0.0F) {
                RenderSystem.blendFunc(774, 768);
                this.textures.bindBlockAtlas();
                RenderSystem.color(1.0F, 1.0F, 1.0F, 0.5F);
                RenderSystem.pushMatrix();
                int tileId = this.level.getTile(h.x, h.y, h.z);
                Tile tile = tileId > 0 ? Tile.tiles[tileId] : null;
                RenderSystem.disableAlphaTest();
                RenderSystem.polygonOffset(-3.0F, -3.0F);
                RenderSystem.enablePolygonOffset();
                double xo = camera.xOld + (camera.x - camera.xOld) * a;
                double yo = camera.yOld + (camera.y - camera.yOld) * a;
                double zo = camera.zOld + (camera.z - camera.zOld) * a;
                if (tile == null) {
                    tile = Tile.rock;
                }

                RenderSystem.enableAlphaTest();
                t.begin();
                t.offset(-xo, -yo, -zo);
                t.noColor();
                int stage = Math.min((int)(this.destroyProgress * this.destroyStages.length), this.destroyStages.length - 1);
                this.tileRenderer.tesselateInWorld(tile, h.x, h.y, h.z, this.destroyStages[stage]);
                t.end();
                t.offset(0.0, 0.0, 0.0);
                RenderSystem.disableAlphaTest();
                RenderSystem.polygonOffset(0.0F, 0.0F);
                RenderSystem.disablePolygonOffset();
                RenderSystem.enableAlphaTest();
                RenderSystem.depthMask(true);
                RenderSystem.popMatrix();
            }
        } else if (inventoryItem != null) {
            RenderSystem.blendFunc(770, 771);
            float br = Mth.sin((float)System.currentTimeMillis() / 100.0F) * 0.2F + 0.8F;
            RenderSystem.color(br, br, br, Mth.sin((float)System.currentTimeMillis() / 200.0F) * 0.2F + 0.5F);
            this.textures.bindBlockAtlas();
            int x = h.x;
            int y = h.y;
            int z = h.z;
            if (h.f == 0) {
                y--;
            }

            if (h.f == 1) {
                y++;
            }

            if (h.f == 2) {
                z--;
            }

            if (h.f == 3) {
                z++;
            }

            if (h.f == 4) {
                x--;
            }

            if (h.f == 5) {
                x++;
            }
        }

        RenderSystem.disableBlend();
        RenderSystem.disableAlphaTest();
    }

    public void renderHitOutline(Player player, HitResult h, int mode, ItemInstance inventoryItem, float a) {
        if (mode == 0 && h.type == HitResult.Type.TILE) {
            RenderSystem.enableBlend();
            RenderSystem.blendFunc(770, 771);
            RenderSystem.color(0.0F, 0.0F, 0.0F, 0.4F);
            RenderSystem.lineWidth(2.0F);
            RenderSystem.disableTexture();
            RenderSystem.depthMask(false);
            float ss = 0.002F;
            int tileId = this.level.getTile(h.x, h.y, h.z);
            if (tileId > 0) {
                Tile.tiles[tileId].updateShape(this.level, h.x, h.y, h.z);
                double xo = player.xOld + (player.x - player.xOld) * a;
                double yo = player.yOld + (player.y - player.yOld) * a;
                double zo = player.zOld + (player.z - player.zOld) * a;
                this.render(Tile.tiles[tileId].getTileAABB(this.level, h.x, h.y, h.z).grow(ss, ss, ss).cloneMove(-xo, -yo, -zo));
            }

            RenderSystem.depthMask(true);
            RenderSystem.enableTexture();
            RenderSystem.disableBlend();
        }
    }

    private void render(AABB b) {
        Tesselator t = Tesselator.instance;
        t.begin(3);
        t.vertex(b.x0, b.y0, b.z0);
        t.vertex(b.x1, b.y0, b.z0);
        t.vertex(b.x1, b.y0, b.z1);
        t.vertex(b.x0, b.y0, b.z1);
        t.vertex(b.x0, b.y0, b.z0);
        t.end();
        t.begin(3);
        t.vertex(b.x0, b.y1, b.z0);
        t.vertex(b.x1, b.y1, b.z0);
        t.vertex(b.x1, b.y1, b.z1);
        t.vertex(b.x0, b.y1, b.z1);
        t.vertex(b.x0, b.y1, b.z0);
        t.end();
        t.begin(1);
        t.vertex(b.x0, b.y0, b.z0);
        t.vertex(b.x0, b.y1, b.z0);
        t.vertex(b.x1, b.y0, b.z0);
        t.vertex(b.x1, b.y1, b.z0);
        t.vertex(b.x1, b.y0, b.z1);
        t.vertex(b.x1, b.y1, b.z1);
        t.vertex(b.x0, b.y0, b.z1);
        t.vertex(b.x0, b.y1, b.z1);
        t.end();
    }

    public void setDirty(int x0, int y0, int z0, int x1, int y1, int z1) {
        this.markChunks(x0, y0, z0, x1, y1, z1, false);
    }

    /** Makes dirty the sections holding the blocks from x0, y0, z0 to x1, y1, z1, and with urgent, builds them before the next frame. */
    private void markChunks(int x0, int y0, int z0, int x1, int y1, int z1, boolean urgent) {
        this.terrain.markDirty(x0, y0, z0, x1, y1, z1, urgent);
    }

    /**
     * Builds the sections marked urgent (see {@link #entityAdded}) before anything of the frame is drawn, the sun's
     * shadow map first: wherever they are, not as the other dirty sections are.
     */
    public void rebuildUrgentChunks() {
        this.terrain.buildUrgent();
    }

    /**
     * Rebuilds before the next frame the chunks round the block a falling block is in, as a change of that block would,
     * and round the open places under it, down to a block that stops light: their light changes as the block goes over
     * to falling (the sky's light comes down where it was), and the shaders take the light it keeps from them away at
     * once (LightVolume.moveFallingBlocks), so those chunks must have it at once too.
     */
    private void rebuildAround(Entity entity) {
        if (!this.terrain.hasGrid() || this.level == null) {
            return;
        }

        int x = Mth.floor(entity.x);
        int y = Mth.floor(entity.y);
        int z = Mth.floor(entity.z);
        int bottom = y;
        while (bottom > 0 && !LightVolume.stopsLight(this.level.getTile(x, bottom - 1, z))) {
            bottom--;
        }

        this.markChunks(x - 1, bottom - 1, z - 1, x + 1, y + 1, z + 1, true);
    }

    public void tileChanged(int x, int y, int z) {
        this.lightVolume.blocksChanged(x, y, z, x, y, z);
        this.setDirty(x - 1, y - 1, z - 1, x + 1, y + 1, z + 1);
    }

    public void setTilesDirty(int x0, int y0, int z0, int x1, int y1, int z1) {
        this.lightVolume.blocksChanged(x0, y0, z0, x1, y1, z1);
        this.setDirty(x0 - 1, y0 - 1, z0 - 1, x1 + 1, y1 + 1, z1 + 1);
    }

    /** Works out which sections are in view this frame. */
    public void cull(Culler culler, float a) {
        // The camera's place, as the frustum was prepared with it.
        Mob camera = this.mc.cameraTargetPlayer;
        double x = camera.xOld + (camera.x - camera.xOld) * a;
        double y = camera.yOld + (camera.y - camera.yOld) * a;
        double z = camera.zOld + (camera.z - camera.zOld) * a;
        this.terrain.cull(culler, x, y, z);
    }

    public void playStreamingMusic(String name, int x, int y, int z) {
        if (name != null) {
            this.mc.gui.setNowPlaying("C418 - " + name);
        }

        this.mc.soundEngine.playStreaming(name, x, y, z, 1.0F, 1.0F);
    }

    public void playSound(String name, double x, double y, double z, float volume, float pitch) {
        float dd = 16.0F;
        if (volume > 1.0F) {
            dd *= volume;
        }

        if (this.mc.cameraTargetPlayer.distanceToSqr(x, y, z) < dd * dd) {
            this.mc.soundEngine.play(name, (float)x, (float)y, (float)z, volume, pitch);
        }
    }

    public void addParticle(String name, double x, double y, double z, double xa, double ya, double za) {
        if (this.mc != null && this.mc.cameraTargetPlayer != null && this.mc.particleEngine != null) {
            double xd = this.mc.cameraTargetPlayer.x - x;
            double yd = this.mc.cameraTargetPlayer.y - y;
            double zd = this.mc.cameraTargetPlayer.z - z;
            double particleDistance = 16.0;
            if (!(xd * xd + yd * yd + zd * zd > particleDistance * particleDistance)) {
                if (name.equals("bubble")) {
                    this.mc.particleEngine.add(new BubbleParticle(this.level, x, y, z, xa, ya, za));
                } else if (name.equals("smoke")) {
                    this.mc.particleEngine.add(new SmokeParticle(this.level, x, y, z, xa, ya, za));
                } else if (name.equals("note")) {
                    this.mc.particleEngine.add(new NoteParticle(this.level, x, y, z, xa, ya, za));
                } else if (name.equals("portal")) {
                    this.mc.particleEngine.add(new PortalParticle(this.level, x, y, z, xa, ya, za));
                } else if (name.equals("explode")) {
                    this.mc.particleEngine.add(new ExplodeParticle(this.level, x, y, z, xa, ya, za));
                } else if (name.equals("flame")) {
                    this.mc.particleEngine.add(new FlameParticle(this.level, x, y, z, xa, ya, za));
                } else if (name.equals("lava")) {
                    this.mc.particleEngine.add(new LavaParticle(this.level, x, y, z));
                } else if (name.equals("footstep")) {
                    this.mc.particleEngine.add(new FootstepParticle(this.textures, this.level, x, y, z));
                } else if (name.equals("splash")) {
                    this.mc.particleEngine.add(new SplashParticle(this.level, x, y, z, xa, ya, za));
                } else if (name.equals("largesmoke")) {
                    this.mc.particleEngine.add(new SmokeParticle(this.level, x, y, z, xa, ya, za, 2.5F));
                } else if (name.equals("reddust")) {
                    this.mc.particleEngine.add(new RedDustParticle(this.level, x, y, z, (float)xa, (float)ya, (float)za));
                } else if (name.equals("snowballpoof")) {
                    this.mc.particleEngine.add(new BreakingItemParticle(this.level, x, y, z, Item.snowBall));
                } else if (name.equals("snowshovel")) {
                    this.mc.particleEngine.add(new SnowShovelParticle(this.level, x, y, z, xa, ya, za));
                } else if (name.equals("slime")) {
                    this.mc.particleEngine.add(new BreakingItemParticle(this.level, x, y, z, Item.slimeBall));
                } else if (name.equals("heart")) {
                    this.mc.particleEngine.add(new HeartParticle(this.level, x, y, z, xa, ya, za));
                } else if (name.equals("leaf")) {
                    this.mc.particleEngine.add(new FallingLeafParticle(this.level, x, y, z));
                }
            }
        }
    }

    /**
     * A falling block comes in the same tick its block goes, and goes in the same tick its block comes (FallingTile): the
     * chunks round it are rebuilt before the next frame, so that the block and the falling block take over from each
     * other between two frames, wherever they are.
     */
    public void entityAdded(Entity entity) {
        if (entity instanceof FallingTile) {
            this.rebuildAround(entity);
        }

        entity.prepareCustomTextures();
        if (entity.customTextureUrl != null) {
            this.textures.addHttpTexture(entity.customTextureUrl, new MobSkinTextureProcessor());
        }

        if (entity.customTextureUrl2 != null) {
            this.textures.addHttpTexture(entity.customTextureUrl2, new MobSkinTextureProcessor());
        }
    }

    public void entityRemoved(Entity entity) {
        if (entity instanceof FallingTile) {
            this.rebuildAround(entity);
        }

        if (entity.customTextureUrl != null) {
            this.textures.removeHttpTexture(entity.customTextureUrl);
        }

        if (entity.customTextureUrl2 != null) {
            this.textures.removeHttpTexture(entity.customTextureUrl2);
        }
    }

    public void skyColorChanged() {
        // The world's light follows the sky in the shaders, so nothing needs building again.
    }

    public void tileEntityChanged(int x, int y, int z, TileEntity te) {
    }

    /** Frees every section's meshes, to give memory back when the game runs out of it. */
    public void deleteChunks() {
        this.terrain.deleteAll();
    }

    public void levelEvent(Player source, int type, int x, int y, int z, int data) {
        Random random = this.level.random;
        switch (type) {
            case 1000:
                this.level.playSound(x, y, z, "random.click", 1.0F, 1.0F);
                break;
            case 1001:
                this.level.playSound(x, y, z, "random.click", 1.0F, 1.2F);
                break;
            case 1002:
                this.level.playSound(x, y, z, "random.bow", 1.0F, 1.2F);
                break;
            case 1003:
                if (Math.random() < 0.5) {
                    this.level.playSound(x + 0.5, y + 0.5, z + 0.5, "random.door_open", 1.0F, this.level.random.nextFloat() * 0.1F + 0.9F);
                } else {
                    this.level.playSound(x + 0.5, y + 0.5, z + 0.5, "random.door_close", 1.0F, this.level.random.nextFloat() * 0.1F + 0.9F);
                }
                break;
            case 1004:
                this.level.playSound(x + 0.5F, y + 0.5F, z + 0.5F, "random.fizz", 0.5F, 2.6F + (random.nextFloat() - random.nextFloat()) * 0.8F);
                break;
            case 1005:
                if (Item.items[data] instanceof RecordingItem) {
                    this.level.playStreamingMusic(((RecordingItem)Item.items[data]).recording, x, y, z);
                } else {
                    this.level.playStreamingMusic(null, x, y, z);
                }
                break;
            case 2000:
                int xd = data % 3 - 1;
                int zd = data / 3 % 3 - 1;
                double xp = x + xd * 0.6 + 0.5;
                double yp = y + 0.5;
                double zp = z + zd * 0.6 + 0.5;

                for (int i = 0; i < 10; i++) {
                    double pow = random.nextDouble() * 0.2 + 0.01;
                    double x2 = xp + xd * 0.01 + (random.nextDouble() - 0.5) * zd * 0.5;
                    double y2 = yp + (random.nextDouble() - 0.5) * 0.5;
                    double z2 = zp + zd * 0.01 + (random.nextDouble() - 0.5) * xd * 0.5;
                    double xa = xd * pow + random.nextGaussian() * 0.01;
                    double ya = -0.03 + random.nextGaussian() * 0.01;
                    double za = zd * pow + random.nextGaussian() * 0.01;
                    this.addParticle("smoke", x2, y2, z2, xa, ya, za);
                }
                break;
            case 2001:
                int tileId = data & 0xFF;
                if (tileId > 0) {
                    Tile tile = Tile.tiles[tileId];
                    this.mc
                        .soundEngine
                        .play(
                            tile.soundType.getBreakSound(),
                            x + 0.5F,
                            y + 0.5F,
                            z + 0.5F,
                            (tile.soundType.getVolume() + 1.0F) / 2.0F,
                            tile.soundType.getPitch() * 0.8F
                        );
                }

                this.mc.particleEngine.destroy(x, y, z, data & 0xFF, data >> 8 & 0xFF);
        }
    }
}
