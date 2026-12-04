package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class SetSpawnPositionPacket extends Packet {
    public int x;
    public int y;
    public int z;

    public void read(DataInputStream dis) throws IOException {
        this.x = dis.readInt();
        this.y = dis.readInt();
        this.z = dis.readInt();
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeInt(this.x);
        dos.writeInt(this.y);
        dos.writeInt(this.z);
    }

    public void handle(PacketListener listener) {
        listener.handleSetSpawn(this);
    }

    public int getEstimatedSize() {
        return 12;
    }
}
