package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class ContainerOpenPacket extends Packet {
    public int containerId;
    public int type;
    public String title;
    public int size;

    public void handle(PacketListener listener) {
        listener.handleContainerOpen(this);
    }

    public void read(DataInputStream dis) throws IOException {
        this.containerId = dis.readByte();
        this.type = dis.readByte();
        this.title = dis.readUTF();
        this.size = dis.readByte();
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeByte(this.containerId);
        dos.writeByte(this.type);
        dos.writeUTF(this.title);
        dos.writeByte(this.size);
    }

    public int getEstimatedSize() {
        return 3 + this.title.length();
    }
}
