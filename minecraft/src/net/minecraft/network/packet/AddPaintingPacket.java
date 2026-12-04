package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import net.minecraft.world.entity.Painting;

public class AddPaintingPacket extends Packet {
    public int id;
    public int x;
    public int y;
    public int z;
    public int dir;
    public String motive;

    public AddPaintingPacket() {
    }

    public AddPaintingPacket(Painting painting) {
        this.id = painting.entityId;
        this.x = painting.xTile;
        this.y = painting.yTile;
        this.z = painting.zTile;
        this.dir = painting.dir;
        this.motive = painting.motive.name;
    }

    public void read(DataInputStream dis) throws IOException {
        this.id = dis.readInt();
        this.motive = readString(dis, Painting.Motive.MAX_MOTIVE_NAME_LENGTH);
        this.x = dis.readInt();
        this.y = dis.readInt();
        this.z = dis.readInt();
        this.dir = dis.readInt();
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeInt(this.id);
        writeString(this.motive, dos);
        dos.writeInt(this.x);
        dos.writeInt(this.y);
        dos.writeInt(this.z);
        dos.writeInt(this.dir);
    }

    public void handle(PacketListener listener) {
        listener.handleAddPainting(this);
    }

    public int getEstimatedSize() {
        return 24;
    }
}
