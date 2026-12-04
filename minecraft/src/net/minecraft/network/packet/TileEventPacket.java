package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class TileEventPacket extends Packet {
    public int x;
    public int y;
    public int z;
    public int b0;
    public int b1;

    public void read(DataInputStream dis) throws IOException {
        this.x = dis.readInt();
        this.y = dis.readShort();
        this.z = dis.readInt();
        this.b0 = dis.read();
        this.b1 = dis.read();
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeInt(this.x);
        dos.writeShort(this.y);
        dos.writeInt(this.z);
        dos.write(this.b0);
        dos.write(this.b1);
    }

    public void handle(PacketListener listener) {
        listener.handleTileEvent(this);
    }

    public int getEstimatedSize() {
        return 12;
    }
}
